# Changelog

## v0.6.0 beta

- 🖱️ **Mouse.** Plug in a USB mouse. Click, drag and scroll anywhere.
  The right button opens the menu, and the arrow in the top bar goes
  back.
- 💾 **USB drives.** Plug in a stick and it shows in Files. Eject it
  there before you pull it out. Settings > USB turns auto-mount off.
- 📺 **A desktop on your TV.** Plug in HDMI and open Desktop. Windows
  tile, and your device apps run on the TV too. It uses no memory until
  you open it. It is a work in progress, so expect rough edges.
- 📶 **Share Wi-Fi with a QR code.** Settings shows one for a saved
  network, after your password. Thanks to
  [@DavisW9](https://github.com/DavisW9).
- 👻 **A new boot screen**, and home is ready about 5 seconds sooner.
  Thanks to [@DavisW9](https://github.com/DavisW9), who built the boot
  animation.
- 📂 Put an app in a folder from home's menu (O).
- 🛍️ The Store lists every app in M5's catalog, read straight from M5, so
  new versions show at once.
- 🔐 **No app gets root.** Apps that ask for it, which v0.5.1 let run,
  now fail. Turning an app's Isolation off takes your password. Apps are
  kept apart more strictly. Thanks to
  [@Zhaolin-Yu](https://github.com/Zhaolin-Yu) for the security report.
- 🔋 Updates install only with 30% battery or the charger.
- 🧑‍💻 For developers: SDK v1, for apps in Rust, C, C++ and Python, and
  a guide to building one ([skills/gh0st-app](skills/gh0st-app)).
- 🐛 Fixes: the screen is fully dark when it turns off, and the LoRa Cap
  works in its apps.

## v0.5.2 beta

- 📂 **Folders on home.** Put apps in a folder in Settings > Apps >
  Folder. A folder shows its apps' pictures. Enter opens it, and Esc takes
  you back. Find in a folder looks only inside it. Thanks to
  [@maxrenke](https://github.com/maxrenke), who built folders in their
  first pull request.
- 📌 **Pin folders too.** P pins what is selected, an app or a folder. A
  pin puts it first where it sits, on home or inside its folder.
- 🐛 Fixes: apps like Mountable can reach what they share with you again.

## v0.5.1 beta

- 🔐 **Apps that need root open again.** RaspyJack and apps like it ask
  for your password on Gh0st's own screen. Or let one run as root without
  asking, as on stock firmware: the Store asks when you install it, and
  Settings > Apps can take it back.
- 💻 **Terminal.** Tap Esc for its menu, and select text to copy with
  Fn+V. Programs that draw their own screen, like Clawputer, no longer
  flicker.
- 🧰 The tools stock apps expect are there: gpg, amixer, aplay, zstd, xz
  and bzip2.
- 🐛 Fixes: an app that adds a broken update source no longer stops your
  updates.

## v0.5.0 beta

- 🎧 **Bluetooth headphones and speakers.** Pair them in Settings and play
  through them. They connect again when Bluetooth comes back on.
- 🏠 **Row, a new home layout.** One large app in the middle with its
  neighbours either side, like the stock launcher. Apps with their own
  picture fill their card.
- 🔌 **The side switch shuts down properly.** The screen says it is
  shutting down, and nothing is lost. Hold Esc on home to restart.
- 🔒 Hold Tab to lock over an app too. The lock screen slides away as you
  unlock.
- 📁 Files can open protected folders after you type your password.
- 🛍️ Every app in the Store installs.
- 🧪 Try what comes next: Settings > System > Updates > Channel > Edge.
- 🐛 Fixes: Bluetooth stays off after a restart, notices over apps no
  longer flicker, and network apps from the Store find the Ethernet port.

## v0.4.0 beta

- 🛡️ **Apps kept apart.** Every app runs in a sandbox of its own. It can't
  read your SSH keys or passwords, change what your terminal runs, or see
  other apps.
- 🎚️ **Network, camera and microphone per app.** Turn any of them off for
  an app in Settings > Apps.
- 🛍️ The Store marks apps that need full access to your device, and asks
  before it installs one.
- 📷 **Film looks** for photos in Camera, and a shutter that answers while
  the last photo saves.
- 🔔 The switcher shows a bell when notifications wait.
- 🌍 Setup and Settings find your country as you type its name.
- 🐛 Fixes: Camera and video use less memory, the first sound after the
  screen wakes plays whole, an app that pauses late comes back, and
  Settings shows whether logs are really kept.

## v0.3.0 alpha

- 📁 **Files.** Browse the card, open zip files like folders, and connect to
  your servers. Any file opens in the right app.
- 📝 **Text.** A simple editor for notes and code. It opens files of any size
  and brings back unsaved changes after a crash.
- 🖼️ **Media.** Photos, videos and music in one app. Music keeps playing while
  you use other apps.
- ⌨️ **Keyboard.** Use the CardputerZero as a keyboard, mouse and remote for
  your computer or phone.
- 🔑 **Keyring.** Keeps your passwords safe. Apps ask before they read one.
- 📋 **Copy and paste** between apps. Locking clears what you copied.
- 🔊 **Sounds.** Soft clicks as you move and choose, and a shutter sound in
  Camera. Turn them off in Settings.
- 🌐 **Network details** in Settings, updated as soon as a connection changes.
- 🔁 Files and Media replace M5's Files and Music apps.
- 🐛 Many fixes, including a way past the lock screen.

Known issue: after some hours, a photo can fail to save. Restart the device.

## v0.2.0 alpha

- 🎨 A new look with sharper text and actions shown above their keys.
- 🖼️ Wallpapers, including your own photos.
- 🔒 A lock screen with the time and your notifications count.
- 🛍️ A better Store with categories, search and install progress.
- 📷 Our own Camera, with photos and 1080p video.
- 🧰 Command-line tools for the pins and the Grove port.

## v0.1.0

The first release.
