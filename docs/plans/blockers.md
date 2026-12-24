# Blockers that need the owner

1. **Connect the Mac to its charger again, and keep the lid open.** At 18:01 on Dec 24 it was on its
   battery, at 44%, with about 1.5 hours left. The battery was also empty at about 05:20, and the work
   stopped until 10:00. The builds use a lot of power, and
   `caffeinate` cannot stop the sleep of an empty battery or of a closed lid.
2. **Give the Apple signing team for a real iPhone.** The app runs only in the simulator now. Open Xcode →
   Settings → Accounts, sign in, and copy the Team ID. Put it in `DEVELOPMENT_TEAM` in `ios/project.yml`.
   This file is public, and a Team ID is not a secret. Then run `ios/build.sh` and start the app on the
   iPhone. The speed and VoiceOver also need a check there.
