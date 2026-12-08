#!/usr/bin/env bash
# Builds the small LGPL FFmpeg that Spark downloads on demand (docs/en/features/ffmpeg.md).
#
#   tools/ffmpeg/build.sh <ffmpeg version> <linux-x86_64 | windows-x86_64> <output folder>
#
# Only what Spark uses is enabled: joining a video track and an audio track into an MP4 without
# re-encoding (HLS streams in MPEG-TS or fragmented MP4, with AAC or MP3 audio; the audio decoders are
# only there so FFmpeg can read the sample rate of a raw AAC or MP3 track) and drawing the first
# frame of a video as a small PNG for the downloads panel. No GPL or non-free parts, no network, and
# zlib (for PNG) is linked in, so the result is one executable with no libraries of its own.
# Runs on Ubuntu; the Windows build is cross-compiled with MinGW-w64.
set -euo pipefail

VERSION="$1"
TARGET="$2"
OUT="$(mkdir -p "$3" && cd "$3" && pwd)"
ZLIB_VERSION="1.3.1"
ZLIB_SHA256="9a93b2b7dfdac77ceba5a558a580e74667dd6fede4585b91eefb60f03b72df23"
# The FFmpeg release signing key: https://ffmpeg.org/download.html#releases
FFMPEG_KEY="FCF986EA15E6E293A5644F10B4322F04D67658D8"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"

case "$TARGET" in
  linux-x86_64)
    HOST_FLAGS=()
    LINK_FLAGS="-static-libgcc"
    ZLIB_HOST=""
    CC=gcc
    EXE=ffmpeg
    STRIP=strip
    ;;
  windows-x86_64)
    HOST_FLAGS=(--target-os=mingw32 --arch=x86_64 --enable-cross-compile --cross-prefix=x86_64-w64-mingw32-)
    LINK_FLAGS="-static-libgcc -static"
    ZLIB_HOST="x86_64-w64-mingw32"
    CC=x86_64-w64-mingw32-gcc
    EXE=ffmpeg.exe
    STRIP=x86_64-w64-mingw32-strip
    ;;
  *)
    echo "Unknown target: $TARGET" >&2
    exit 1
    ;;
esac

# Sources, checked before anything is built.
curl -fsSL -o "ffmpeg-$VERSION.tar.xz" "https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz"
curl -fsSL -o "ffmpeg-$VERSION.tar.xz.asc" "https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz.asc"
curl -fsSL -o ffmpeg-devel.asc "https://ffmpeg.org/ffmpeg-devel.asc"
export GNUPGHOME="$WORK/gnupg"
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --import ffmpeg-devel.asc
gpg --batch --status-fd 1 --verify "ffmpeg-$VERSION.tar.xz.asc" "ffmpeg-$VERSION.tar.xz" \
  | grep -q "^\[GNUPG:\] VALIDSIG $FFMPEG_KEY " \
  || { echo "The FFmpeg source is not signed by the FFmpeg release key" >&2; exit 1; }

curl -fsSL -o "zlib-$ZLIB_VERSION.tar.gz" \
  "https://github.com/madler/zlib/releases/download/v$ZLIB_VERSION/zlib-$ZLIB_VERSION.tar.gz"
echo "$ZLIB_SHA256  zlib-$ZLIB_VERSION.tar.gz" | sha256sum -c -

# zlib, static, for the target.
PREFIX="$WORK/prefix"
tar xf "zlib-$ZLIB_VERSION.tar.gz"
(
  cd "zlib-$ZLIB_VERSION"
  CC="$CC" AR="${ZLIB_HOST:+$ZLIB_HOST-}ar" RANLIB="${ZLIB_HOST:+$ZLIB_HOST-}ranlib" CFLAGS="-O2" \
    ./configure --static --prefix="$PREFIX" >/dev/null
  make -j"$(nproc)" libz.a >/dev/null
  make install >/dev/null
)

tar xf "ffmpeg-$VERSION.tar.xz"
cd "ffmpeg-$VERSION"
./configure \
  "${HOST_FLAGS[@]}" \
  --prefix="$WORK/install" \
  --pkg-config-flags=--static \
  --extra-cflags="-I$PREFIX/include" \
  --extra-ldflags="-L$PREFIX/lib $LINK_FLAGS" \
  --disable-everything \
  --disable-autodetect \
  --disable-shared --enable-static \
  --disable-doc --disable-debug --disable-network \
  --disable-programs --enable-ffmpeg \
  --disable-avdevice \
  --enable-small \
  --enable-zlib \
  --enable-protocol=file,pipe \
  --enable-demuxer=mov,matroska,mpegts,aac,mp3 \
  --enable-muxer=mp4,mov,image2pipe \
  --enable-parser=h264,hevc,aac,aac_latm,ac3,mpegaudio,opus,vp8,vp9,av1 \
  --enable-bsf=aac_adtstoasc,extract_extradata,h264_mp4toannexb,hevc_mp4toannexb,vp9_superframe,null \
  --enable-decoder=h264,hevc,vp8,vp9,mpeg4,aac,aac_latm,mp3float,mp3,ac3,opus \
  --enable-encoder=png \
  --enable-filter=scale,setsar,format,null,anull,aformat,aresample \
  --enable-swscale --enable-swresample
make -j"$(nproc)"
"$STRIP" "$EXE"

NAME="ffmpeg-$VERSION-$TARGET"
[ "$TARGET" = windows-x86_64 ] && NAME="$NAME.exe"
cp "$EXE" "$OUT/$NAME"
gzip -9 -n -c "$EXE" > "$OUT/$NAME.gz"
cp COPYING.LGPLv2.1 "$OUT/COPYING.LGPLv2.1"
cp "$WORK/ffmpeg-$VERSION.tar.xz" "$OUT/"
