plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "org.orelauncher.android"
    compileSdk = 36

    // Prefer already-installed local NDK (or ANDROID_NDK_HOME) so Gradle never downloads a duplicate NDK.
    val resolvedNdkVersion = System.getenv("ANDROID_NDK_VERSION")
        ?: run {
            val sdkDir = System.getenv("ANDROID_HOME")
                ?: System.getenv("ANDROID_SDK_ROOT")
                ?: "${System.getenv("LOCALAPPDATA")}\\Android\\Sdk"
            file("$sdkDir/ndk")
                .listFiles()
                ?.filter { it.isDirectory }
                ?.map { it.name }
                ?.sortedDescending()
                ?.firstOrNull()
        }
    if (!resolvedNdkVersion.isNullOrBlank()) {
        ndkVersion = resolvedNdkVersion
    }

    defaultConfig {
        applicationId = "com.pilauncher"
        minSdk = 26
        // Keep targetSdk=34 alongside android:pageSizeCompat="enabled" so Android 15/16+
        // 16 KB page-size devices run 4 KB-aligned OpenJDK/LWJGL/MobileGlues/Pojav .so libs cleanly.
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0-alpha.1"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }

        externalNativeBuild {
            cmake {
                cppFlags += listOf("-std=c++17", "-Wall", "-Wextra")
            }
        }
    }

    // Enable Gradle CMake automatically when Android SDK CMake is installed; otherwise
    // `build-android.ps1` pre-compiles `libore_jre_exec.so` directly with NDK clang++.
    val sdkRootDir = System.getenv("ANDROID_HOME")
        ?: System.getenv("ANDROID_SDK_ROOT")
        ?: "${System.getenv("LOCALAPPDATA")}\\Android\\Sdk"
    val hasSdkCmake = file("$sdkRootDir/cmake")
        .listFiles()
        ?.any { it.isDirectory } == true

    if (hasSdkCmake) {
        externalNativeBuild {
            cmake {
                path = file("src/main/cpp/CMakeLists.txt")
            }
        }
    }

    signingConfigs {
        val customStorePath = System.getenv("ORE_ANDROID_KEYSTORE")
        if (!customStorePath.isNullOrBlank() && file(customStorePath).isFile) {
            create("releaseCustom") {
                storeFile = file(customStorePath)
                storePassword = System.getenv("ORE_ANDROID_KEYSTORE_PASSWORD") ?: ""
                keyAlias = System.getenv("ORE_ANDROID_KEY_ALIAS") ?: ""
                keyPassword = System.getenv("ORE_ANDROID_KEY_PASSWORD") ?: ""
            }
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("releaseCustom")
                ?: signingConfigs.getByName("debug")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    sourceSets {
        getByName("main") {
            java.srcDirs("src/main/java", "src/main/kotlin")
            jniLibs.srcDirs("src/main/jniLibs")
            assets.srcDirs("src/main/assets")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.annotation:annotation:1.9.1")
}
