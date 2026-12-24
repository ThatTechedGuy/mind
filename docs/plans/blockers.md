# Blockers that need the owner

1. **Keep the Mac on its charger, with the lid open.** The charger is connected since about 18:09 on
   Dec 24. The battery was empty at about 05:20, and the work stopped until 10:00. The builds use a lot of power, and
   `caffeinate` cannot stop the sleep of an empty battery or of a closed lid.
2. **Give the Apple signing team for a real iPhone.** The app runs only in the simulator now. Open Xcode →
   Settings → Accounts, sign in, and copy the Team ID. Put it in `DEVELOPMENT_TEAM` in `ios/project.yml`.
   This file is public, and a Team ID is not a secret. Then run `ios/build.sh` and start the app on the
   iPhone. The speed and VoiceOver also need a check there.
