# Blockers that need the owner

1. **Connect the Mac to power.** It runs on its battery: 84% at 00:01, 52% at 02:01, 26% at 03:10,
   10% at 04:17, and 5% at 04:47 on Dec 24. The builds use a lot
   of power, and `caffeinate` cannot stop the sleep of an empty battery or of a closed lid. Connect the
   charger and keep the lid open. If the Mac stops, the work goes on from `progress.md` when it is back.
2. **Give the Apple signing team for a real iPhone.** The app runs only in the simulator now. Open Xcode →
   Settings → Accounts, sign in, and copy the Team ID. Put it in `DEVELOPMENT_TEAM` in `ios/project.yml`.
   This file is public, and a Team ID is not a secret. Then run `ios/build.sh` and start the app on the
   iPhone. The speed and VoiceOver also need a check there.
