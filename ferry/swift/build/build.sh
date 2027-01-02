set +e
T=11.0; C="-Xlinker -not_for_dyld_shared_cache -O -swift-version 5 -parse-as-library -emit-library -emit-module -enable-library-evolution -no-verify-emitted-module-interface"
swiftc --version; xcrun --show-sdk-version; uname -m
F=/System/Library/Frameworks
for a in x86_64 arm64; do
  mkdir -p b/$a/comb b/$a/ui; t=$a-apple-macosx$T
  clang++ -std=c++17 -O2 -target $t -fPIC -c ocb/COpenCombineHelpers/COpenCombineHelpers.cpp -Iocb/COpenCombineHelpers/include -o b/$a/help.o
  swiftc $C -target $t -module-name Combine -I ocb/COpenCombineHelpers/include $(find ocb/OpenCombine -name '*.swift') b/$a/help.o -lc++ -Xlinker -install_name -Xlinker $F/Combine.framework/Versions/A/Combine -emit-module-path b/$a/comb/Combine.swiftmodule -o b/$a/Combine 2> out/combine-$a.txt; echo combine $a $?
  swiftc $C -target $t -module-name DeveloperToolsSupporz mods/DeveloperToolsSupport.swift -Xlinker -install_name -Xlinker $F/DeveloperToolsSupport.framework/Versions/A/DeveloperToolsSupport -emit-module-path b/$a/ui/DeveloperToolsSupporz.swiftmodule -o b/$a/dts 2> out/dts-$a.txt
  swiftc $C -target $t -module-name Symbolz mods/Symbols.swift -Xlinker -install_name -Xlinker $F/Symbols.framework/Versions/A/Symbols -emit-module-path b/$a/ui/Symbolz.swiftmodule -o b/$a/syl 2> out/syl-$a.txt
  swiftc $C -target $t -module-name SwiftUJ -I b/$a/ui sui/*.swift b/$a/dts b/$a/syl -Xlinker -install_name -Xlinker $F/SwiftUI.framework/Versions/A/SwiftUI -emit-module-path b/$a/ui/SwiftUJ.swiftmodule -o b/$a/SwiftUI 2> out/ui-$a.txt; echo ui $a $?
done
# the same library under the name that apps ask for (a name of the same length, so nothing moves)
for a in x86_64 arm64; do [ -f b/$a/SwiftUI ] && cp b/$a/SwiftUI b/$a/SwiftUJ && python3 -c "import sys;p=sys.argv[1];d=open(p,'rb').read();open(p,'wb').write(d.replace(b'SwiftUJ',b'SwiftUI').replace(b'DeveloperToolsSupporz',b'DeveloperToolsSupport').replace(b'Symbolz',b'Symbols'))" b/$a/SwiftUI && codesign -fs - b/$a/SwiftUI; done
grep -h error: out/ui-x86_64.txt | sort | uniq | head -150 > out/ui-errors.txt
grep -h error: out/combine-x86_64.txt | sort | uniq | head -50 > out/combine-errors.txt
for n in Combine SwiftUI; do
  [ -f b/x86_64/$n ] && cp b/x86_64/$n out/$n.x86_64 && nm -gUj b/x86_64/$n | xcrun swift-demangle > out/$n.exports.txt
done
# the smaller libraries: built under a name of the same length, then named as apps ask for them
L=b/x86_64; mkdir -p $L/m; t=x86_64-apple-macosx$T
mod() { # file, name while building, where apps look for it, more
  f=$1; n=$2; at=$3; shift 3
  swiftc $C -target $t -module-name $n -I $L/ui -I $L/comb -I $L/m -I ocb/COpenCombineHelpers/include -I mods/kinds mods/$f.swift "$@" -Xlinker -install_name -Xlinker "$at" -emit-module-path $L/m/$n.swiftmodule -o $L/$f 2> out/mod-$f.txt; echo mod $f $?
  [ -f $L/$f ] && { cp $L/$f $L/m/$n.lib; python3 -c "import sys;p,a,b=sys.argv[1:];d=open(p,'rb').read();open(p,'wb').write(d.replace(a.encode(),b.encode()).replace(b'Notificationz',b'Notifications').replace(b'SpecialKez',b'SpecialKey').replace(b'AsyncBytez',b'AsyncBytes').replace(b'Invalidatinz',b'Invalidating').replace(b'Invalidationz',b'Invalidations').replace(b'Configuratioo',b'Configuration').replace(b'Foundatioz',b'Foundation').replace(b'ExtensionFoundatiom',b'ExtensionFoundation').replace(b'StandardComparatoz',b'StandardComparator').replace(b'LocalizationValuz',b'LocalizationValue').replace(b'FormatStylf',b'FormatStyle').replace(b'_Arz',b'_Arg').replace(b'DirectoryHinz',b'DirectoryHint').replace(b'6Regiom',b'6Region').replace(b'LanguageCodf',b'LanguageCode').replace(b'8Languagf',b'8Language').replace(b'Symbolz',b'Symbols').replace(b'SwiftUJ',b'SwiftUI').replace(b'DeveloperToolsSupporz',b'DeveloperToolsSupport'))" $L/$f $n $f; codesign -fs - $L/$f; cp $L/$f out/$f.mod; }
}
mod UniformTypeIdentifiers UniformTypeIdentifierz /usr/lib/swift/libswiftUniformTypeIdentifiers.dylib -Xlinker -undefined -Xlinker dynamic_lookup
mod DeveloperToolsSupport DeveloperToolsSupporz $F/DeveloperToolsSupport.framework/Versions/A/DeveloperToolsSupport
mod Symbols Symbolz $F/Symbols.framework/Versions/A/Symbols
mod Foundation Foundatioz /usr/lib/swift/libswiftFoundationMore.dylib
S=$(xcrun --show-sdk-path); python3 alias.py $L/m/Foundatioz.lib alias.txt $S/$F/Foundation.framework/Foundation.tbd $S/$F/CoreGraphics.framework/CoreGraphics.tbd $S/usr/lib/swift/libswiftDispatch.tbd $S/usr/lib/swift/libswiftFoundation.tbd $S/usr/lib/swift/libswiftCoreGraphics.tbd; cp alias.txt out/; mod Foundation Foundatioz /usr/lib/swift/libswiftFoundationMore.dylib -Xlinker -alias_list -Xlinker alias.txt
mod AppKit AppKiz /usr/lib/swift/libswiftAppKitMore.dylib $L/m/DeveloperToolsSupporz.lib $L/m/Foundatioz.lib
S=$(xcrun --show-sdk-path); python3 alias.py $L/m/AppKiz.lib alias-ak.txt $S/$F/AppKit.framework/AppKit.tbd $S/usr/lib/swift/libswiftAppKit.tbd; cp alias-ak.txt out/; mod AppKit AppKiz /usr/lib/swift/libswiftAppKitMore.dylib $L/m/DeveloperToolsSupporz.lib $L/m/Foundatioz.lib -Xlinker -alias_list -Xlinker alias-ak.txt
mod IOKit IOKiz /usr/lib/swift/libswiftIOKit.dylib
mod QuartzCore QuartzCorf /usr/lib/swift/libswiftQuartzCore.dylib -Xlinker -undefined -Xlinker dynamic_lookup
mod ExtensionFoundation ExtensionFoundatiom /usr/lib/swift/libswiftExtensionFoundation.dylib
mod ExtensionKit ExtensionKiu /usr/lib/swift/libswiftExtensionKit.dylib $L/m/ExtensionFoundatiom.lib
mod CryptoKit CryptoKiz $F/CryptoKit.framework/Versions/A/CryptoKit
mod CoreAudio ZoreAudio /usr/lib/swift/libswiftCoreAudio.dylib
mod Charts Chartz $F/Charts.framework/Versions/A/Charts $L/SwiftUJ $L/Combine
mod WidgetKit WidgetKiu $F/WidgetKit.framework/Versions/A/WidgetKit
mod Network Networl $F/Network.framework/Versions/A/Network
mod _QuickLook_SwiftUI _QuickLook_SwiftUJ $F/_QuickLook_SwiftUI.framework/Versions/A/_QuickLook_SwiftUI $L/SwiftUJ $L/Combine $L/m/DeveloperToolsSupporz.lib $L/m/Foundatioz.lib $L/m/AppKiz.lib $L/m/Symbolz.lib
swiftc $C -target $t -module-name OwnLog -module-abi-name os -I mods/logs mods/os.swift -Xlinker -undefined -Xlinker dynamic_lookup -Xlinker -install_name -Xlinker /usr/lib/swift/libswiftos.dylib -o $L/os 2> out/mod-os.txt; echo mod os $?; cp $L/os out/os.mod
# which types are laid out for good, by name only
for m in SwiftUI SwiftUICore Combine; do find $(xcrun --show-sdk-path)/System/Library/Frameworks/$m.framework -name 'arm64e-apple-macos.swiftinterface' | head -1; done | while read f; do grep -ohE '(@frozen|^) *(@[a-zA-Z_.]+(\([^)]*\))? )*public (struct|enum) [A-Za-z_]+' "$f" | sed -E 's/^.*(@frozen).*(struct|enum) /F /; s/^.*public (struct|enum) /- /'; done | sort -u > out/frozen.txt
# what the real ones look like from outside
cp probe.swift probe1.swift; python3 cull.py probe1.swift probe out/probe-apple-missing.txt -swift-version 5 && ./probe > out/probe.txt 2>&1
sed 's/^import SwiftUI/import SwiftUJ/; /^func m(/,$d' probe.swift > probe2.swift; python3 cull.py probe2.swift probe2 out/probe-missing.txt -swift-version 5 -target x86_64-apple-macosx15.0 -I b/x86_64/ui -I b/x86_64/comb -I ocb/COpenCombineHelpers/include b/x86_64/SwiftUJ b/x86_64/Combine b/x86_64/syl; cp probe2 out/probe-ours.x86_64
# the same little program with Apple's SwiftUI and with ours
mkdir -p t; swiftc -swift-version 5 -target arm64-apple-macosx12.0 test.swift -o t/apple 2> out/test-err.txt; echo test $?
sed 's/^import SwiftUI/import SwiftUJ/' test.swift > test2.swift; swiftc -swift-version 5 -target arm64-apple-macosx12.0 -I b/arm64/ui -I b/arm64/comb -I ocb/COpenCombineHelpers/include test2.swift b/arm64/SwiftUJ b/arm64/Combine b/arm64/syl -emit-executable -o t/ours 2> out/test2-err.txt
for x in b/arm64/SwiftUJ t/ours; do install_name_tool -change $F/DeveloperToolsSupport.framework/Versions/A/DeveloperToolsSupport $PWD/b/arm64/dts -change $F/Symbols.framework/Versions/A/Symbols $PWD/b/arm64/syl $x; done; codesign -fs - b/arm64/SwiftUJ
install_name_tool -change $F/SwiftUI.framework/Versions/A/SwiftUI $PWD/b/arm64/SwiftUJ t/ours; for x in t/ours b/arm64/SwiftUJ; do install_name_tool -change $F/Combine.framework/Versions/A/Combine $PWD/b/arm64/Combine $x; codesign -fs - $x; done; codesign -fs - t/ours
for p in apple ours; do [ -f t/$p ] || continue; (cd t; mkdir -p p-$p; ./$p p-$p > ../out/run-$p.txt 2>&1 & q=$!; for i in $(seq 40); do sleep 1; kill -0 $q 2>/dev/null || break; done; kill -9 $q 2>/dev/null; wait $q; echo $p $?); cp -R t/p-$p out/; done
sleep 4; ls -t ~/Library/Logs/DiagnosticReports/*.ips 2>/dev/null | head -1 | while read f; do head -c 12000 "$f" > out/crash.txt; done
swiftc -swift-version 5 -parse-as-library -target arm64-apple-macosx13.0 sizes.swift -o sz1 2> out/sizes-err.txt && ./sz1 > out/sizes-apple.txt 2>&1
sed 's/^import SwiftUI/import SwiftUJ/' sizes.swift > sizes2.swift; swiftc -swift-version 5 -parse-as-library -target arm64-apple-macosx13.0 -I b/arm64/ui -I b/arm64/comb -I ocb/COpenCombineHelpers/include sizes2.swift b/arm64/SwiftUJ b/arm64/Combine b/arm64/syl -emit-executable -o sz2 2> out/sizes2-err.txt; install_name_tool -change $F/SwiftUI.framework/Versions/A/SwiftUI $PWD/b/arm64/SwiftUJ sz2; install_name_tool -change $F/Combine.framework/Versions/A/Combine $PWD/b/arm64/Combine sz2; codesign -fs - sz2; ./sz2 > out/sizes-ours.txt 2>&1
swiftc -swift-version 5 -parse-as-library -target x86_64-apple-macosx13.0 sizes.swift -o out/sizes.x86_64 2>/dev/null
swiftc -swift-version 5 -parse-as-library -target x86_64-apple-macosx14.0 life.swift -o out/life.x86_64 2> out/life-err.txt; swiftc -swift-version 5 -parse-as-library -target arm64-apple-macosx14.0 life.swift -o life1 2>/dev/null && (./life1 > out/life-apple.txt 2>&1 & q=$!; sleep 12; kill -9 $q 2>/dev/null)
swiftc -swift-version 5 -target x86_64-apple-macosx12.0 test.swift -o out/test.x86_64 2>/dev/null
for f in wide/*.swift; do n=$(basename $f .swift); swiftc -swift-version 5 -parse-as-library -emit-library -target x86_64-apple-macosx15.0 $f -o out/wide-$n.x86_64 2> out/wide-$n.txt; done
python3 cull.py kinds.swift k1 out/kinds-gone.txt -swift-version 5 -target arm64-apple-macosx15.0; ./k1 > out/kinds-apple.txt 2>&1
sed 's/^import SwiftUI/import SwiftUJ/' kinds.swift > kinds2.swift; python3 cull.py kinds2.swift k2 out/kinds-missing.txt -swift-version 5 -target arm64-apple-macosx15.0 -I b/arm64/ui -I b/arm64/comb -I ocb/COpenCombineHelpers/include b/arm64/SwiftUJ b/arm64/Combine b/arm64/syl
install_name_tool -change $F/SwiftUI.framework/Versions/A/SwiftUI $PWD/b/arm64/SwiftUJ -change $F/Symbols.framework/Versions/A/Symbols $PWD/b/arm64/syl k2; install_name_tool -change $F/Combine.framework/Versions/A/Combine $PWD/b/arm64/Combine k2; codesign -fs - k2; ./k2 > out/kinds-ours.txt 2>&1
cp kinds2.swift kinds3.swift; swiftc -swift-version 5 -target x86_64-apple-macosx15.0 -I b/x86_64/ui -I b/x86_64/comb -I ocb/COpenCombineHelpers/include b/x86_64/SwiftUJ b/x86_64/Combine b/x86_64/syl kinds3.swift -emit-executable -module-name kinds2 -o out/kinds-ours.x86_64 2> out/kinds3.txt
python3 cull.py kinds.swift k12 out/kinds12-gone.txt -swift-version 5 -target arm64-apple-macosx12.0; ./k12 > out/kinds12-apple.txt 2>&1
# which functions are written out in the caller, by name only
for m in SwiftUI SwiftUICore; do cat $(find $(xcrun --show-sdk-path)/System/Library/Frameworks/$m.framework -name 'arm64e-apple-macos.swiftinterface' | head -1); done | grep '@inlinable' | grep -E ' (func|init|var)\b' | sed -E 's/^.* (func|var) +([A-Za-z0-9_]+).*(some [A-Z][A-Za-z.]*).*$/\1 \2 some/; s/^.* (func|init|var) *([A-Za-z0-9_]*).*$/\1 \2/' | sort | uniq -c > out/inlined.txt
ls -la out b/*
