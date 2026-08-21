# 1.0.0

## 08/21/2026

1. [](#new)
    * First stable release. The import path, the browser TUI, the scoring
      engine and new-release polling have all settled, so the version now says
      so. Nothing in the library format or the config keys is expected to move
      under you from here.
1. [](#improved)
    * Reworded the README's status section. It described the project as an
      early scaffold, which stopped being true a while ago and undersold the
      parts that are solid. Native library sync is still the youngest piece and
      the README now says exactly that instead of hedging about the whole tool.

# 0.1.0

## 08/14/2026

1. [](#new)
    * Initial release. Imports an `audible-cli` export or syncs natively by
      registering a virtual device, browses and sorts your library by purchase
      date, listening progress, length and release date, and polls Audible's
      public catalog for new books from the authors and series you actually
      finish, weighted by your real listening habits rather than by what you
      happen to own. Everything stays local: one SQLite file, one auth file, no
      server and no telemetry.
