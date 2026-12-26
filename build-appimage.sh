#!/bin/sh
# Builds SELVAGE-x86_64.AppImage for Linux PCs. Needs only Docker.
set -e
cd "$(dirname "$0")"
docker build -q -t selvage-appimage -f pc/appimage.Dockerfile pc >/dev/null
docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/work" -w /work -e HOME=/tmp -e CARGO_HOME=/tmp/cargo \
    selvage-appimage sh -ec '
    cargo build --release --locked -p selvage --target-dir target/appimage
    D=target/appimage/AppDir
    rm -rf "$D"
    install -Dm755 target/appimage/release/selvage "$D/usr/bin/selvage"
    install -Dm755 /usr/lib/x86_64-linux-gnu/libSDL2-2.0.so.0 "$D/usr/lib/libSDL2-2.0.so.0"
    install -Dm644 /opt/SDL2-LICENSE.txt "$D/usr/share/doc/SDL2/LICENSE.txt"
    install -Dm644 LICENSE "$D/usr/share/doc/selvage/LICENSE"
    install -Dm644 pc/selvage.desktop "$D/selvage.desktop"
    install -Dm644 pc/selvage.png "$D/selvage.png"
    printf "%s\n" "#!/bin/sh" "HERE=\"\$(dirname \"\$(readlink -f \"\$0\")\")\"" \
        "LD_LIBRARY_PATH=\"\$HERE/usr/lib\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}\" exec \"\$HERE/usr/bin/selvage\" \"\$@\"" > "$D/AppRun"
    chmod +x "$D/AppRun"
    ARCH=x86_64 /opt/appimagetool --appimage-extract-and-run --no-appstream --runtime-file /opt/runtime "$D" SELVAGE-x86_64.AppImage
'
ls -l SELVAGE-x86_64.AppImage
