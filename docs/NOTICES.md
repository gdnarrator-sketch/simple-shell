# What SimpleOS is built with

SimpleOS is released under the [MIT License](../LICENSE). These parts come from others:

| Part | Where it is | License |
| --- | --- | --- |
| libc++ and libc++abi of the LLVM Project, built for Intel Macs | `ferry/cxx/libc++.z`, used when a Mac app is written in C++ | Apache License 2.0 with LLVM Exceptions, <https://llvm.org/LICENSE.txt> |
| The names and parameters of OpenGL's functions, from the Khronos Group's registry | `ferry/src/gl.txt` | Apache License 2.0, <https://github.com/KhronosGroup/OpenGL-Registry> |
| The time zone database, through the crate jiff-tzdb | for dates in Mac apps | public domain; the crate is under the Unlicense or MIT |
| Swift's libraries, as built and signed by the Swift project (Swift 6.4) | `ferry/swift/kit.xz`, used when a Mac app is written in Swift | Apache License 2.0 with Runtime Library Exception, <https://swift.org/LICENSE.txt> |
| OpenCombine by Sergej Jaskiewicz and others, changed to fit in Combine's place | `ferry/swift/kit.xz`, for the same apps | MIT, `ferry/swift/OpenCombine-LICENSE.txt` |
| The typefaces Inter, JetBrains Mono and Dancing Script | `assets` | SIL Open Font License 1.1, see the license files beside them |
| Lucide, the line symbols | `assets` | ISC License, see `assets/Lucide-LICENSE.txt` |
| The libraries named in `Cargo.toml` and `ferry/Cargo.toml` | fetched when it is built | MIT, Apache 2.0 or BSD, each as stated by its authors |

Nothing in the layer for Mac apps comes from Apple: it answers what those apps ask for with code of its own.
