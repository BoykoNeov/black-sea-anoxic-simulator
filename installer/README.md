# Installer (D71)
Native Win32 GUI was assessed and deliberately not built as a
separate implementation: it would duplicate the interface and
drift from the Rust-core web GUI (localhost single exe). Instead
this Inno Setup script packages both exes + README into a
Windows installer. Build on Windows with Inno Setup 6:
`iscc installer\black-sea.iss`. Exes are cross-compiled and not
yet run on physical Windows.
