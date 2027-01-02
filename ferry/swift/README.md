# SwiftUI for the Mac layer

Written for SimpleOS from the public documentation and from what Apple's SwiftUI shows from outside: sizes, the names and
layout of its types, and the output of the same small programs. None of Apple's code is in here.

- `ui/` – the library itself. Views become items that know how large they want to be, and ordinary AppKit views are put in place.
- `build/` – the smaller libraries around it, and the programs that compare ours with the Mac's (`kinds`, `probe`, `sizes`, `life`, `wide`).
- `sui.yml` – the workflow that builds it all on GitHub's Macs. `mkcombine.py` gets Combine ready out of OpenCombine (MIT).
