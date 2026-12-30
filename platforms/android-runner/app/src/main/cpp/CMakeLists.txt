cmake_minimum_required(VERSION 3.22.1)
project(ore_android_runtime LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_STANDARD 11)

find_library(LOG_LIB log REQUIRED)
find_library(ANDROID_LIB android REQUIRED)
find_library(DL_LIB dl REQUIRED)

add_library(ore_jre_exec SHARED
    ore_jre_exec.cpp
)

target_compile_options(ore_jre_exec PRIVATE
    -Wall
    -Wextra
    -fvisibility=hidden
)

target_link_libraries(ore_jre_exec
    ${LOG_LIB}
    ${ANDROID_LIB}
    ${DL_LIB}
)
