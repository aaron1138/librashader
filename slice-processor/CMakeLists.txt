cmake_minimum_required(VERSION 3.10)
project(SliceProcessor)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# This is now a simple application that does not need to link
# against any special libraries, as it will call the CLI tool
# as a subprocess.

add_executable(slice-processor main.cpp)
