#!/usr/bin/env bash
# Con FASTIFY_MIRA=1 se deja medir por cable; esa no se reparte.
# Compila el APK. Uso: bash movil/compila.sh [x86_64|arm64] [final] . Con «final» sale la versión firmada, para instalar en un móvil. Necesita herramientas/android (ver movil/LEEME.md).
set -euo pipefail
cd "$(dirname "$0")/.."; R="$(pwd -W 2>/dev/null || pwd)"; A="${1:-x86_64}"; V=$([ "${2:-}" = final ] && echo Release || echo Debug); G=movil/gen/android; M=$G/app/src/main
case $A in x86_64) T=x86_64-linux-android; ABI=x86_64; F=X86_64;; arm64) T=aarch64-linux-android; ABI=arm64-v8a; F=Arm64;; *) echo "¿$A?"; exit 1;; esac
# Lo que deja puesto scripts/instalador.ps1 es para Windows.
unset CFLAGS CXXFLAGS CARGO_TARGET_DIR CARGO_ENCODED_RUSTFLAGS
export PATH="$HOME/.cargo/bin:$PATH" RUSTUP_HOME="$R/herramientas/rust-android"
export ANDROID_HOME="${ANDROID_HOME:-$(cygpath -m "$LOCALAPPDATA")/Android/Sdk}"; export NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export JAVA_HOME="C:/Program Files/Android/Android Studio/jbr"
B="$NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"; t=${T//-/_}
export "CC_$t=$B/${T}29-clang.cmd" "CXX_$t=$B/${T}29-clang++.cmd" "AR_$t=$B/llvm-ar.exe" "CARGO_TARGET_${t^^}_LINKER=$B/${T}29-clang.cmd"
export WRY_ANDROID_PACKAGE=app.fastify WRY_ANDROID_LIBRARY=fastify_movil TAURI_ANDROID_PACKAGE_UNESCAPED=app.fastify
export WRY_ANDROID_KOTLIN_FILES_OUT_DIR="$R/$M/java/app/fastify/generated" TAURI_ANDROID_PROJECT_PATH="$R/$G"
export CARGO_PROFILE_RELEASE_STRIP=symbols
# Sin rutas de este PC dentro del programa, como en scripts/instalador.ps1. Al final se comprueba.
C="$(cygpath -w "${CARGO_HOME:-$HOME/.cargo}")"; W="$(cygpath -w "$R")"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$W=fastify"$'\x1f'"--remap-path-prefix=$C=cargo"
export "CFLAGS_$t=-ffile-prefix-map=$C=cargo -ffile-prefix-map=${C//\\//}=cargo" "CXXFLAGS_$t=-ffile-prefix-map=$C=cargo -ffile-prefix-map=${C//\\//}=cargo"
# El número de versión es el de la app: 0.3.1 es la 301.
N=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); printf 'tauri.android.versionName=%s\ntauri.android.versionCode=%s\n' "$N" "$(echo "$N" | awk -F. '{print $1*10000+$2*100+$3}')" > $G/app/tauri.properties
mkdir -p $M/jniLibs/$ABI $M/assets $M/java/app/fastify/generated
(cd ui && npx vite build --mode movil) 2>&1 | grep -iE "error|built" || true
cargo build --release -p fastify-movil --target $T --target-dir target/android 2>&1 | grep -E "^(error|warning)|Finished" -A6
if grep -aqi "users.$(basename "$HOME")" target/android/$T/release/libfastify_movil.so; then echo "El programa lleva rutas de este PC"; exit 1; fi
cp target/android/$T/release/libfastify_movil.so herramientas/android/jniLibs/$ABI/*.so $M/jniLibs/$ABI/; rm -f $M/jniLibs/$ABI/libplayer.so
cp movil/tauri.conf.json $M/assets/tauri.conf.json
# Las licencias de lo ajeno viajan con la app.
rm -rf $M/assets/avisos; mkdir -p $M/assets/avisos; cp movil/avisos/*.txt src-tauri/avisos/*GPL-*.txt ui/src/fonts/OFL.txt $M/assets/avisos/; cp LICENSE $M/assets/avisos/LICENCIA-Fastify.txt
[ ! -f herramientas/discord/License-Notices.txt ] || cp herramientas/discord/License-Notices.txt $M/assets/avisos/Discord.txt
# El yt-dlp oficial y las piezas que recomienda, en un solo zip. El suyo lleva una línea delante que Android no sabe saltarse.
python -I -c "
import glob,zipfile,sys
b=zipfile.ZipFile(sys.argv[1],'w',zipfile.ZIP_DEFLATED)
for f in [sys.argv[2],*sorted(glob.glob(sys.argv[3]+'/*.whl'))]:
    a=zipfile.ZipFile(f)
    for n in a.namelist():
        if not n.endswith('/') and n!='__main__.py' and n not in b.namelist(): b.writestr(n,a.read(n))
b.close()" $M/assets/yt-dlp.zip herramientas/android/bajado/yt-dlp herramientas/android/ruedas
cd $G && ./gradlew --console=plain -q :app:assemble$F$V -x rustBuild$F$V
find app/build/outputs/apk -name "*.apk" -newer app/build.gradle.kts -exec ls -la {} \;
