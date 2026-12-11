# satoshi-lotto
A small Bitcoin solo mining application for Linux, with CPU and GPU support. Built for experimentation, learning and a little bit of luck.
This is the first public alpha of Satoshi Lotto.

I've been working on a small Bitcoin solo mining application for ordinary computers, and I think it's time to see what other people think of it.
CPU and experimental GPU mining are included, along with temperature monitoring, different mining modes and basic mining statistics.
Two Linux builds are available: DEB and AppImage.
Please remember that this is an early release. Hardware compatibility is still limited, and finding a Bitcoin block with a CPU or GPU is extremely unlikely.
If you find a bug or something doesn't work on your machine, please let me know.
# ₿ Satoshi Lotto

**What if your old computer got lucky one day?**

Satoshi Lotto started as a little experiment. I wanted to see if I could make Bitcoin solo mining accessible again to people who don't own expensive mining hardware.

Of course, the chances of finding a Bitcoin block with a regular computer are extremely small. This project isn't about making money or competing with ASIC mining farms. It's about experimenting, learning and having a bit of fun along the way.

## What it does

Satoshi Lotto provides a simple desktop interface for Bitcoin solo mining using your CPU or GPU.

- CPU mining with Eco, Balanced and Performance modes.
- Experimental GPU mining with Eco and Balanced modes.
- Real-time hashrate and mining statistics.
- Temperature monitoring and automatic thermal protection.
- SoloLuck pool support and custom pool configuration.
- Mining directly to your own Bitcoin address.
- No registration, subscriptions or developer mining fees.
- No servers operated by the project.

The application uses CPUMiner-OPT for CPU mining and BFGMiner for GPU mining.

## Downloads

The first Linux alpha is available in two formats:

- Debian package (.deb) for Ubuntu, Linux Mint and compatible distributions.
- AppImage for other compatible Linux distributions.

Both versions are built for 64-bit x86 computers.

### Debian / Ubuntu / Linux Mint

Download the DEB package from the Releases section and install it using your package manager.

### AppImage

Download the AppImage, make it executable and open it.

You can also do this from a terminal:

`chmod +x Satoshi-Lotto-0.3.1-amd64.AppImage`

`./Satoshi-Lotto-0.3.1-amd64.AppImage`

GPU support depends on your hardware, OpenCL drivers and available temperature sensors.

## Getting started

Open the application, enter your Bitcoin receiving address, choose a mining mode and start mining.

Never enter your wallet seed phrase or private key. Only a public Bitcoin receiving address is needed.

I recommend starting with Eco mode and keeping an eye on your temperatures.

## Antivirus warnings

Something worth mentioning before you download the application: cryptocurrency mining software is often flagged by antivirus products.
During my initial VirusTotal tests, these were the results:
https://www.virustotal.com/gui/file/28fce9ef942435f2ade65f412e87fdcfb400db6cd8a25c7baeb42467f5949cf6?
https://www.virustotal.com/gui/file/d97a9a8d94f54d7046998b4107264aaffbfd2db43ec1224817731849e4a7bf26?
https://www.virustotal.com/gui/file/f74bc3c3fa1e1a2d37f41707c57225ae232483d47b9d33bc2a0bb2980629887d?

| Component | Detections |
|---|---:|
| Satoshi Lotto application | 0 |
| CPUMiner-OPT | 26 |
| BFGMiner | 14 |
| DEB package | 19 |
| AppImage | 1 |

The difference between package results may come from how antivirus engines inspect their contents. A lower detection count does not necessarily mean a package is safer.
Please review the source code and make your own decision before running the software.

## Current development status

Version 0.3.1 is an early public alpha.
CPU mining has been tested with accepted shares. GPU mining has been tested on AMD Radeon integrated graphics, but an accepted GPU share still needs to be confirmed.
here will probably be bugs, hardware compatibility issues and things that need improvement.
Windows support is something I would like to explore later. An Android version may also be considered.

## A few important things

Mining consumes electricity, generates heat and may increase hardware wear.
The chances of finding a Bitcoin block with ordinary computer hardware are extraordinarily small. Please don't spend money on hardware or electricity expecting to make a profit from this project.
The thermal protection features are experimental and should not be treated as a guarantee against overheating.

## Built with

- Rust
- Tauri
- TypeScript
- CPUMiner-OPT
- BFGMiner
- OpenCL

## Feedback

I'd really like to hear what other people think about this little project.
If you try it, feel free to report bugs, share your hashrate, suggest improvements or let me know which hardware and Linux distribution you're using.
Even negative feedback is welcome. That's how projects get better.

## Credits and licensing

Thanks to the original developers and contributors of CPUMiner-OPT, BFGMiner and the other open-source components used in this project.
Third-party components remain subject to their respective licenses. See the accompanying license files and corresponding source code.

Thanks for stopping by, and good luck.

— gr
