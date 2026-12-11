# Building Satoshi Lotto

The original v0.3.1 Linux builds were produced on Linux Mint.

The source trees for CPUMiner-OPT and BFGMiner are included
in this repository. See ENGINE-VERSIONS.txt and BUILD-INFO.txt
for the original revisions and compiler settings.

## CPU miner

From the repository root:

    cd cpuminer-opt
    ./autogen.sh
    CFLAGS="-O3 -march=native -Wall" ./configure --with-curl
    make -j2

The original binary was optimized for the build machine.
Compatibility with older CPUs is not guaranteed.

## GPU miner

From the repository root:

    cd bfgminer
    NOSUBMODULES=1 ./autogen.sh
    ./configure --enable-opencl --disable-other-drivers --disable-adl --without-curses
    make -j2

## Desktop application

After compiling both mining engines, run the resource
packaging script from the repository root:

    bash scripts/package-miners.sh

Then build the desktop application:

    cd satoshi-lotto-ui
    npm ci
    npm run tauri build -- --bundles deb,appimage

A working Rust, Node.js, Tauri and native C build
environment is required, together with patchelf and the
development libraries required by both mining engines.

These instructions describe the original build process.
A clean-machine rebuild has not yet been verified.

GPU support in this alpha is limited to the supported AMD
configuration with readable temperature sensors.

Nothing needs to be mined during compilation.
