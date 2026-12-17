Overflow Warning user guide
===========================

An unofficial fan-made launcher that runs Path to Nowhere (무기미도) more smoothly on WSA-Next
(Android for Windows) on your PC. "Oww" is the graphics module (DLL) made by this project, and
"WSA-Next original" means the files that originally came with WSA-Next.

The launcher is available in Korean and English. By default (Auto) it follows your Windows display
language, and you can change it in Advanced › Launcher › Language.


1. Requirements
---------------
- Windows 11 64-bit, version 21H2 or later
  (WSA-Next also has an older build for Windows 10 and a preview for ARM PCs (Snapdragon X), but
  Overflow Warning has only been tested on Windows 11 x64. Oww cannot be used on ARM PCs.)
- CPU virtualization (Intel VT-x / AMD SVM) must be enabled in BIOS/UEFI (needed by Virtual Machine
  Platform).
- A CPU with AVX2 (most recent CPUs; some low-end Pentium/Celeron models lack it). Without AVX2 you
  cannot use Oww and the game runs with the WSA-Next original files only.
- Free disk space (what is stored where):
    - Android data (including the game)  always C: (under %LOCALAPPDATA%\Packages)  15 GB or more
    - Oww texture cache                  C: by default, can be moved                up to 8 GB by default (Off/4/8/12/32 GB)
    - Shader cache                       C: by default, can be moved                a few hundred MB
    - WSA-Next image                     the drive WSA-Next is installed on (C: by default)  3-4 GB
  With everything on C: you need about 30 GB free on C:. You can move both caches to another drive
  such as D: in Advanced › Cache › Cache location (see section 4).
- A Google account (to get the game from the Play Store)


2. Installation
---------------
(1) Install WSA-Next
    1) Download it from https://github.com/wesmar/wsa-next/releases/latest
       - WSA-Next.msi (installer): get this one in most cases. Later, the "Update app" button in the
         WSA-Next window can fetch a new WSA-Next version in a few seconds.
       - WSA-Next.zip (portable version, no installation): extract it and run WSA-Next.exe.
         In this version the update button only opens the releases page.
    2) Run WSA-Next.msi. WSA-Next is installed to C:\Program Files\WSA-Next.
    3) Open WSA-Next and click "Install". When Windows asks for administrator permission, click "Yes".
       WSA-Next downloads the Android 15 image itself, checks it and installs it.
    4) When asked whether to turn on "Developer Mode" and "Virtual Machine Platform", allow it.
       Windows restarts once at this point.
       (This is the Developer Mode in Windows settings. "Developer mode (adb)" in step (4) below is a
       different setting inside WSA, and it is off in a freshly installed WSA.)
    5) The first start takes a few minutes. That is normal.
       Android prepares its default apps and data for the first time, like a new phone, so the fan
       may run for a while. The app list in WSA settings shows "0 apps found" until Android has fully
       started, then the apps appear one by one (YouTube last). After that, it starts in a few
       seconds.
    6) Check that it worked: Android apps open like normal Windows windows, and the Start menu shows
       Android apps plus "Android Settings" and "Android Files". A WSA-Next icon also appears in the
       notification area next to the clock.
    Good to know:
    - Install location: C:\Program Files\WSA-Next by default. Android data (apps, games, accounts)
      is stored under %LOCALAPPDATA%\Packages on C:, no matter where WSA-Next is installed.
    - If you already have the Microsoft Store version of WSA, it is replaced by WSA-Next, and your
      Android apps and data are kept.
    - If a download is interrupted, it resumes next time. Until the installation finishes, the
      previous state is kept as it was.
    - If you run the x64 WSA-Next on an ARM PC, WSA-Next tells you to use WSA-Next-arm64.msi.
      Oww is x64 only, so it cannot be used on ARM PCs. Do not click "Install Oww" in the launcher
      on an ARM PC.
    - For other WSA-Next problems, ask on the WSA-Next issues page:
      https://github.com/wesmar/wsa-next/issues

(2) Extract and run Overflow Warning
    Download OverflowWarning-v<version>.zip from https://github.com/cfnnit/OverflowWarning/releases,
    extract it to any folder and run OverflowWarning.exe.
    (Keep the dll folder next to the exe.)

(3) "Install on this PC"
    This is the top row of the "Setup" checklist on the first screen; click its "Install" button. The launcher is copied to
    %LOCALAPPDATA%\Mugimido, "Overflow Warning" shortcuts are created on the desktop and in the
    Start menu, and the launcher restarts.
    From then on, start it from the shortcut. You can delete the folder you extracted.

(4) Go through the "Setup" checklist from top to bottom
    - Developer mode (adb): "Turn on"
    - adb tools: "Download" (Google's official tools, about 15 MB)
    - Google Play device registration:
      To Google, a freshly installed WSA-Next is a "new uncertified device". It has to be registered
      once for the Play Store to work properly.
      1) Click "Register" in the launcher. The device ID is copied to the clipboard, and Google's
         registration page (https://www.google.com/android/uncertified) opens in your browser.
         (Clicking WSA-Next's Windows notification "Register this PC with Google Play" does the
         same.)
      2) On Google's page: sign in with your Google account -> paste the device ID (Ctrl+V) ->
         click "Register" on Google's page
      3) Wait a few minutes, then open the Play Store and sign in.
         Chrome, WebView and the Play Store then update themselves to the latest versions.
      4) Tick "Done" in the launcher
      If you get stuck:
      - Signing in before registering may be refused, and Google may send a "sign-in from a new
        Android device" security email. Both are Google's usual reaction to a new device. Register
        first, then sign in again.
      - If the "uncertified device" screen keeps appearing after registering: in the WSA-Next
        window menu, click Android › Google Play › Refresh Google Play check, then open the Play
        Store again.
        (Without this, it can take days until Play services check with Google again.)
        If you have just registered, Google may still be processing it, so wait a little and try
        again before registering a second time.
      - If the Play Store shows "Updating Google Play for you … Couldn't finish the update",
        registering fixes it.
      - Updating WSA-Next keeps the registration, but if you uninstall and reinstall it, it is a new
        device and must be registered again.
    - Install Path to Nowhere: "Start WSA, check" -> "Open Play Store" and install the game -> when
      the installation is finished, "Check again"
    - Oww graphics module: "Install Oww" (WSA is stopped if it is running; click "Yes" if Windows
      asks for administrator permission)

(5) Start the game
    When every item has a green check mark, click "Start game" on the main screen.


3. Main screen
--------------
- Start game: starts Android (if it is off) and then the game. The first time can take 1-3 minutes.
- Start WSA / Stop WSA: only starts or stops Android. When you are done playing, use "Stop WSA" to
  get the memory back.
- Check updates: tells you whether there is a new launcher version or a new WSA-Next / Android
  version (nothing is downloaded automatically).
- Discord icon (bottom left): opens the feedback server.
- Advanced (bottom right): see section 4.


4. Advanced
-----------
- Start options: "Report 4 CPU cores" (raises the battle frame rate a lot), "Audio thread priority"
  (reduces sound stutter). Both are on by default.
- Status: WSA, graphics module (Oww / WSA-Next original), WSA-Next version, and more.
- Cache: shader cache on/off, texture cache size (Off / 4GB / 8GB / 12GB / 32GB, default 8GB),
  usage bars, and "Clear" (only while WSA is stopped).
  Cache location: moves the folder where both caches (shader and texture) are stored to another
  drive such as D:. With WSA stopped, pick a folder with "Change…" ("Default" goes back to the
  original location).
  Cache files are not moved. At the new location the caches start empty and fill up again as you
  play, so loading may be a little slower the first few times. The caches at the old location
  (by default angle-blob-cache and angle-texture-cache in %LOCALAPPDATA%\WSA-Next) can be deleted
  with "Delete old caches and change" or kept with "Keep old caches and change".
  The new location is used from the next time WSA starts.
- Graphics: detailed ASTC options. If you are not sure, leave them as they are.
- Manage: "Install Oww" / "Restore WSA-Next original".
- Launcher: language ("언어 · Language": Auto / 한국어 / English; Auto follows the Windows display
  language; applies immediately), change the background picture (choose any picture file yourself;
  the picture is not copied, only its path is remembered), "Check setup again", version and notices.

The other settings take effect the next time WSA starts.


5. Troubleshooting
------------------
- WSA does not stop: the launcher shows a command to run in an administrator command
  prompt (taskkill /F /PID <number>). Search for "cmd" in the Start menu -> Run as administrator -> paste
  the command and press Enter.
- Sound stutters: try closing heavy programs such as browsers or recording software.
  Also check that "Audio thread priority" is on.
- Not enough space on C:: in Advanced › Cache, lower the texture cache size (4GB or Off),
  or change "Cache location" to another drive such as D:. Lowering the size or turning the cache off
  leaves the existing cache in place, so to free space right away, click "Clear" for the texture
  cache (and the shader cache if needed) while WSA is stopped.
  When changing the cache location, choose "Delete old caches and change" to delete the old
  cache on C:.
  Android data (including the game) always stays on C:.
- After updating or reinstalling WSA-Next: graphics go back to the WSA-Next original files.
  Click "Install Oww" again in Advanced › Manage.
- The picture looks wrong or the game does not start: go back to the original files with
  Advanced › Manage › "Restore WSA-Next original", compare, and let us know on Discord
  (below).
- To uninstall WSA-Next: File › Uninstall in the WSA-Next window. If you choose to keep Android data
  (Keep Android data), your apps and game data are kept and used again the next time you install;
  if you choose to remove everything (Remove everything), they are deleted too.
  However, WSA-Next does not delete Oww's caches (angle-blob-cache and angle-texture-cache in the
  cache location), the settings file (%LOCALAPPDATA%\WSA-Next\mugimido.ini) or the launcher folder
  (%LOCALAPPDATA%\Mugimido). First empty both caches with "Clear" in the launcher, or delete these
  folders yourself.


6. Feedback
-----------
Discord: https://discord.gg/H3dVYcMAyx


7. Risk notice
--------------
- "Report 4 CPU cores" and "Audio thread priority" briefly use Android's adb root feature.
- They do not touch the game files, but because this is an unofficial tool, the risk to your account
  cannot be said to be zero. Use it at your own discretion and responsibility.


* All game images and resources are the property of AISNO Games.
* This program is a non-commercial fan-made tool and is not affiliated with the official service.
