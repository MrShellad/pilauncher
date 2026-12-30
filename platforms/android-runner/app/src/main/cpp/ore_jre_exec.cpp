/*
 * OreLauncher Android OpenJDK JNI Execution Bridge (`libore_jre_exec.so`)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Attribution:
 * The Android bionic OpenJDK `dlopen(libjli.so) -> JLI_Launch(...)` launch flow,
 * `ANativeWindow` surface handoff, and POSIX `pipe()` + `dup2()` stdout/stderr capture
 * design are informed by PojavLauncher (https://github.com/PojavLauncherTeam/PojavLauncher,
 * GNU GPL v3.0) and ZalithLauncher 2 (https://github.com/ZalithLauncher/ZalithLauncher2,
 * GNU GPL v3.0). Implemented cleanly from scratch for OreLauncher's dual-process `:game`
 * and `:worker` architecture with zero upstream branding and strict token log redaction.
 */

#include <android/log.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <dlfcn.h>
#include <errno.h>
#include <jni.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include <atomic>
#include <mutex>
#include <string>
#include <vector>

#define ORE_LOG_TAG "OreJreExec"
#define ORE_LOGI(...) __android_log_print(ANDROID_LOG_INFO, ORE_LOG_TAG, __VA_ARGS__)
#define ORE_LOGW(...) __android_log_print(ANDROID_LOG_WARN, ORE_LOG_TAG, __VA_ARGS__)
#define ORE_LOGE(...) __android_log_print(ANDROID_LOG_ERROR, ORE_LOG_TAG, __VA_ARGS__)

namespace {

using JliLaunchFn = int (*)(
    int argc,
    char **argv,
    int jargc,
    const char **jargv,
    int appclassc,
    const char **appclassv,
    const char *fullversion,
    const char *dotversion,
    const char *pname,
    const char *lname,
    jboolean javaargs,
    jboolean cpwildcard,
    jboolean javaw,
    jint ergo
);

std::mutex g_window_mutex;
ANativeWindow *g_active_window = nullptr;
int g_surface_width = 0;
int g_surface_height = 0;

struct PipeForwarderArgs {
    JavaVM *vm;
    jobject callback_global;
    jmethodID on_line_method;
    int read_fd;
    std::string stream_name;
};

void *pipe_reader_thread(void *raw_arg) {
    auto *args = static_cast<PipeForwarderArgs *>(raw_arg);
    JNIEnv *env = nullptr;
    if (args->vm->AttachCurrentThread(&env, nullptr) != JNI_OK || env == nullptr) {
        close(args->read_fd);
        delete args;
        return nullptr;
    }

    jstring j_stream = env->NewStringUTF(args->stream_name.c_str());
    char buf[2048];
    std::string pending;

    for (;;) {
        ssize_t n = read(args->read_fd, buf, sizeof(buf));
        if (n <= 0) {
            if (n < 0 && errno == EINTR) continue;
            break;
        }
        pending.append(buf, static_cast<size_t>(n));
        size_t pos = 0;
        while ((pos = pending.find('\n')) != std::string::npos) {
            std::string line = pending.substr(0, pos);
            if (!line.empty() && line.back() == '\r') {
                line.pop_back();
            }
            pending.erase(0, pos + 1);

            jstring j_line = env->NewStringUTF(line.c_str());
            if (j_line != nullptr) {
                env->CallVoidMethod(args->callback_global, args->on_line_method, j_stream, j_line);
                if (env->ExceptionCheck()) {
                    env->ExceptionClear();
                }
                env->DeleteLocalRef(j_line);
            }
        }
    }

    if (!pending.empty()) {
        jstring j_line = env->NewStringUTF(pending.c_str());
        if (j_line != nullptr) {
            env->CallVoidMethod(args->callback_global, args->on_line_method, j_stream, j_line);
            if (env->ExceptionCheck()) {
                env->ExceptionClear();
            }
            env->DeleteLocalRef(j_line);
        }
    }

    if (j_stream != nullptr) {
        env->DeleteLocalRef(j_stream);
    }
    env->DeleteGlobalRef(args->callback_global);
    close(args->read_fd);
    args->vm->DetachCurrentThread();
    delete args;
    return nullptr;
}

bool start_std_redirect(JNIEnv *env, int target_fd, const char *stream_name, jobject callback) {
    int fds[2] = {-1, -1};
    if (pipe(fds) != 0) {
        ORE_LOGE("pipe() failed for %s: %s", stream_name, strerror(errno));
        return false;
    }
    if (dup2(fds[1], target_fd) < 0) {
        ORE_LOGE("dup2() failed for %s: %s", stream_name, strerror(errno));
        close(fds[0]);
        close(fds[1]);
        return false;
    }
    close(fds[1]);

    JavaVM *vm = nullptr;
    if (env->GetJavaVM(&vm) != JNI_OK || vm == nullptr) {
        close(fds[0]);
        return false;
    }
    jclass cb_cls = env->GetObjectClass(callback);
    jmethodID mid = env->GetMethodID(cb_cls, "onLogLine", "(Ljava/lang/String;Ljava/lang/String;)V");
    env->DeleteLocalRef(cb_cls);
    if (mid == nullptr) {
        if (env->ExceptionCheck()) env->ExceptionClear();
        close(fds[0]);
        return false;
    }

    auto *args = new PipeForwarderArgs{
        vm,
        env->NewGlobalRef(callback),
        mid,
        fds[0],
        stream_name,
    };
    pthread_t tid;
    if (pthread_create(&tid, nullptr, pipe_reader_thread, args) != 0) {
        env->DeleteGlobalRef(args->callback_global);
        close(fds[0]);
        delete args;
        return false;
    }
    pthread_detach(tid);
    return true;
}

}  // namespace

extern "C" {

/**
 * Exposes the active `ANativeWindow` to LWJGL3-Android / EGL renderers inside `:game`.
 */
__attribute__((visibility("default")))
ANativeWindow *ore_get_active_native_window(void) {
    std::lock_guard<std::mutex> lock(g_window_mutex);
    return g_active_window;
}

__attribute__((visibility("default")))
int ore_get_surface_width(void) {
    std::lock_guard<std::mutex> lock(g_window_mutex);
    return g_surface_width;
}

__attribute__((visibility("default")))
int ore_get_surface_height(void) {
    std::lock_guard<std::mutex> lock(g_window_mutex);
    return g_surface_height;
}

JNIEXPORT void JNICALL
Java_org_orelauncher_android_runtime_JreLauncher_nativeSetSurface(
    JNIEnv *env,
    jobject /* thiz */,
    jobject surface,
    jint width,
    jint height
) {
    std::lock_guard<std::mutex> lock(g_window_mutex);
    if (g_active_window != nullptr) {
        ANativeWindow_release(g_active_window);
        g_active_window = nullptr;
    }
    if (surface != nullptr) {
        g_active_window = ANativeWindow_fromSurface(env, surface);
        g_surface_width = static_cast<int>(width);
        g_surface_height = static_cast<int>(height);
        if (g_active_window != nullptr && width > 0 && height > 0) {
            ANativeWindow_setBuffersGeometry(g_active_window, width, height, 0);
        }
    } else {
        g_surface_width = 0;
        g_surface_height = 0;
    }
}

JNIEXPORT jboolean JNICALL
Java_org_orelauncher_android_runtime_JreLauncher_nativeStartStdioRedirect(
    JNIEnv *env,
    jobject /* thiz */,
    jobject callback
) {
    if (callback == nullptr) return JNI_FALSE;
    setvbuf(stdout, nullptr, _IOLBF, 0);
    setvbuf(stderr, nullptr, _IONBF, 0);
    bool ok_out = start_std_redirect(env, STDOUT_FILENO, "stdout", callback);
    bool ok_err = start_std_redirect(env, STDERR_FILENO, "stderr", callback);
    return (ok_out && ok_err) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_org_orelauncher_android_runtime_JreLauncher_nativeChdir(
    JNIEnv *env,
    jobject /* thiz */,
    jstring j_dir
) {
    if (j_dir == nullptr) return JNI_FALSE;
    const char *dir = env->GetStringUTFChars(j_dir, nullptr);
    if (dir == nullptr) return JNI_FALSE;
    int rc = chdir(dir);
    env->ReleaseStringUTFChars(j_dir, dir);
    return (rc == 0) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_org_orelauncher_android_runtime_JreLauncher_nativePreloadLibrary(
    JNIEnv *env,
    jobject /* thiz */,
    jstring j_path
) {
    if (j_path == nullptr) return JNI_FALSE;
    const char *path = env->GetStringUTFChars(j_path, nullptr);
    if (path == nullptr) return JNI_FALSE;
    void *handle = dlopen(path, RTLD_GLOBAL | RTLD_LAZY);
    if (handle == nullptr) {
        ORE_LOGW("dlopen(%s) failed: %s", path, dlerror());
    }
    env->ReleaseStringUTFChars(j_path, path);
    return (handle != nullptr) ? JNI_TRUE : JNI_FALSE;
}

/**
 * Loads `libjli.so` via `dlopen` and invokes `JLI_Launch(...)` with sanitized argv.
 *
 * Never prints argv entries to logcat (protects Microsoft `--accessToken`).
 */
JNIEXPORT jint JNICALL
Java_org_orelauncher_android_runtime_JreLauncher_nativeLaunchJli(
    JNIEnv *env,
    jobject /* thiz */,
    jstring j_libjli_path,
    jobjectArray j_args
) {
    if (j_libjli_path == nullptr || j_args == nullptr) {
        ORE_LOGE("nativeLaunchJli called with null arguments");
        return -1;
    }

    const char *libjli_path = env->GetStringUTFChars(j_libjli_path, nullptr);
    if (libjli_path == nullptr) return -1;

    void *libjli = dlopen(libjli_path, RTLD_GLOBAL | RTLD_LAZY);
    if (libjli == nullptr) {
        ORE_LOGE("Failed to dlopen libjli at %s: %s", libjli_path, dlerror());
        env->ReleaseStringUTFChars(j_libjli_path, libjli_path);
        return -2;
    }
    env->ReleaseStringUTFChars(j_libjli_path, libjli_path);

    auto jli_launch = reinterpret_cast<JliLaunchFn>(dlsym(libjli, "JLI_Launch"));
    if (jli_launch == nullptr) {
        ORE_LOGE("dlsym(JLI_Launch) failed: %s", dlerror());
        return -3;
    }

    jsize argc = env->GetArrayLength(j_args);
    std::vector<std::string> owned_args;
    owned_args.reserve(static_cast<size_t>(argc));
    for (jsize i = 0; i < argc; ++i) {
        auto j_str = static_cast<jstring>(env->GetObjectArrayElement(j_args, i));
        if (j_str != nullptr) {
            const char *utf = env->GetStringUTFChars(j_str, nullptr);
            if (utf != nullptr) {
                owned_args.emplace_back(utf);
                env->ReleaseStringUTFChars(j_str, utf);
            } else {
                owned_args.emplace_back();
            }
            env->DeleteLocalRef(j_str);
        } else {
            owned_args.emplace_back();
        }
    }

    std::vector<char *> argv;
    argv.reserve(owned_args.size() + 1);
    for (auto &s : owned_args) {
        argv.push_back(s.data());
    }
    argv.push_back(nullptr);

    ORE_LOGI("Invoking JLI_Launch with %d argument(s)", static_cast<int>(owned_args.size()));

    return jli_launch(
        static_cast<int>(owned_args.size()),
        argv.data(),
        0,
        nullptr,
        0,
        nullptr,
        "",
        "",
        "java",
        "java",
        JNI_FALSE,
        JNI_FALSE,
        JNI_FALSE,
        0
    );
}

}  // extern "C"
