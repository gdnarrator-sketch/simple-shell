#!/bin/bash
# Builds the test programs for the Mac (Intel) with zig: pip install ziglang
cd "$(dirname "$0")"; o=${1:-/tmp/mac/t}; mkdir -p $o
for f in *.m; do python3 -m ziglang cc -target x86_64-macos.12.0 -O1 -fobjc-arc -fblocks -Wno-everything -Wl,-undefined,dynamic_lookup $f -o $o/${f%.m} || exit 1; done
L=$(python3 -c "import ziglang,os;print(os.path.dirname(ziglang.__file__))")/lib/libcxx
python3 -m ziglang c++ -target x86_64-macos.12.0 -O1 -std=c++20 -Wno-everything -c cxx.cc -o $o/cxx.o && python3 -m ziglang cc -target x86_64-macos.12.0 $o/cxx.o /tmp/mac/cxx/libc++.1.dylib -o $o/cxx
