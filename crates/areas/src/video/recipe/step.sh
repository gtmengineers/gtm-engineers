#!/bin/sh
# The fixed steps of a video job. The AI decides (which moments, the hook, the framing); these do the mechanical work,
# the same way every time. Run from the job's folder:  sh recipe/step.sh <step> [numbers]
# Steps: tools · listen · frames <every-seconds> · frame <second> · shots · list · cut <n> · reframe <n> <0..1> ·
# ok <n> <words> · join · say <words>
# When the company has its own speech key, the app runs this with HEAR_WITH (elevenlabs or openai) and HEAR_PASS (the
# key) in the environment for that run only; listening then goes to that service instead of the local speech tool,
# which isn't fetched. The key is never written to a file or printed.
set -u
cd "$(dirname "$0")/.." || exit 2
. recipe/env                      # TOOLS=<the shared tools folder>, written by the app
LOCK=recipe/tools.lock
mkdir -p tmp frames out make
note() { printf '%s|%s\n' "$1" "$2" >> progress.log; }
die() { printf 'STOP: %s\n' "$1" >&2; printf 'x|%s\n' "$1" >> progress.log; exit 1; }
num() { case "$1" in ''|*[!0-9.]*) die "not a number: $1";; esac; }

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) PLAT=darwin-arm64; EXE="";;
  Darwin-x86_64) PLAT=darwin-x64; EXE="";;
  MINGW*|MSYS*|CYGWIN*) PLAT=win-x64; EXE=".exe";;
  *) PLAT=other; EXE="";;
esac
BIN="$TOOLS/$PLAT"
FFMPEG="$BIN/ffmpeg$EXE"; FFPROBE="$BIN/ffprobe$EXE"; SPEECH="$BIN/speech$EXE"; MODEL="$TOOLS/any/speech-model"
sha() { if command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | cut -d' ' -f1; else sha256sum "$1" | cut -d' ' -f1; fi; }

# Fetch what's missing from the pinned list; keep a file only when its sha256 matches.
tools() {
  [ "$PLAT" = other ] && die "Video needs a Mac or a Windows PC"
  mkdir -p "$BIN" "$TOOLS/any" "$TOOLS/.get"
  # With the company's own speech service the local speech tool isn't needed.
  need() { if [ -n "${HEAR_WITH:-}" ]; then grep -E "^($PLAT|any)\|" "$LOCK" | grep -v -E '^[^|]*\|speech'; else grep -E "^($PLAT|any)\|" "$LOCK"; fi; }
  total=$(need | wc -l | tr -d ' '); k=0
  need | while IFS='|' read -r plat name pack url sum inside; do
    k=$((k + 1)); dest="$TOOLS/$plat/$name"
    [ -e "$dest" ] && [ -f "$TOOLS/$plat/.ok-$name-$sum" ] && continue
    note "$((k * 8))" "Getting the video tools · one time ($k of $total)"
    case "$url" in https://github.com/*) ;; *) die "not on the pinned list: $url";; esac
    tmp="$TOOLS/.get/$name.$$"; rm -rf "$tmp" "$tmp.d"
    curl -fsSL --proto '=https' --retry 3 --max-time 1800 -o "$tmp" "$url" || die "The video tools couldn't be downloaded · check the internet connection"
    [ "$(sha "$tmp")" = "$sum" ] || { rm -f "$tmp"; die "A downloaded tool didn't match its fingerprint · nothing was kept"; }
    rm -rf "$dest"
    case "$pack" in
      gz) gunzip -c "$tmp" > "$dest" || die "couldn't unpack $name";;
      tbz) mkdir -p "$tmp.d" && tar -xjf "$tmp" -C "$tmp.d" "$inside" && mv "$tmp.d/$inside" "$dest" || die "couldn't unpack $name";;
      tbz-dir) mkdir -p "$tmp.d" && tar -xjf "$tmp" -C "$tmp.d" && mv "$tmp.d/$inside" "$dest" || die "couldn't unpack $name";;
      *) die "unknown pack $pack";;
    esac
    rm -rf "$tmp" "$tmp.d"; [ -d "$dest" ] || chmod +x "$dest"
    : > "$TOOLS/$plat/.ok-$name-$sum"
  done || exit 1
  [ -x "$FFMPEG" ] || die "The video tools aren't complete"
  [ -n "${HEAR_WITH:-}" ] || { [ -x "$SPEECH" ] && [ -d "$MODEL" ]; } || die "The video tools aren't complete"
  echo "tools ready"
}

# The company's own speech service: the sound in pieces of about 9 minutes (split at a pause), each sent once (a
# retry reuses the pieces already heard), the words with their times appended to words.tsv.
hear() {
  case "$HEAR_WITH" in
    elevenlabs) who=ElevenLabs; url="${HEAR_AT:-https://api.elevenlabs.io}/v1/speech-to-text";;
    openai) who=OpenAI; url="${HEAR_AT:-https://api.openai.com}/v1/audio/transcriptions";;
    *) die "unknown speech service";;
  esac
  case "${HEAR_PASS:-}" in ''|*[!A-Za-z0-9_.:-]*) die "Your $who key doesn't look right · add it again in Creatives › Who pays";; esac
  # Never more than the app held money for.
  if awk -v d="$1" -v m="${HEAR_MAX:-0}" 'BEGIN{exit !(m > 0 && d > m)}'; then die "This recording is longer than the price it was started at · start it again to see the price for all of it"; fi
  : > tmp/hear.csv; prev=0; k=0
  for c in $(printf '%s' "$2" | tr ',' ' '); do
    awk -v c="$c" -v p="$prev" 'BEGIN{exit !(c - p >= 540)}' || continue
    printf 'h%04d,%s,%s\n' "$k" "$prev" "$c" >> tmp/hear.csv; prev=$c; k=$((k + 1))
  done
  printf 'h%04d,%s,%s\n' "$k" "$prev" "$1" >> tmp/hear.csv
  total=$((k + 1)); i=0; : > words.tsv
  while IFS=, read -r name from to; do
    i=$((i + 1))
    if [ ! -s "tmp/$name.json" ]; then
      note 30 "Listening to the recording · $who ($i of $total)"
      "$FFMPEG" -v error -y -ss "$from" -to "$to" -i tmp/audio.wav -ac 1 -c:a aac -b:a 48k "tmp/$name.m4a" </dev/null || die "couldn't split the sound"
      if [ "$HEAR_WITH" = elevenlabs ]; then
        code=$(printf 'header = "xi-api-key: %s"\n' "$HEAR_PASS" | curl -sS -K - --retry 2 --max-time 1800 -o "tmp/$name.got" -w '%{http_code}' \
          -F model_id=scribe_v2 -F language_code=en -F timestamps_granularity=word -F tag_audio_events=false -F diarize=false \
          -F "file=@tmp/$name.m4a;type=audio/mp4" "$url" 2>/dev/null)
      else
        code=$(printf 'header = "authorization: Bearer %s"\n' "$HEAR_PASS" | curl -sS -K - --retry 2 --max-time 1800 -o "tmp/$name.got" -w '%{http_code}' \
          -F model=whisper-1 -F language=en -F response_format=verbose_json -F 'timestamp_granularities[]=word' \
          -F "file=@tmp/$name.m4a;type=audio/mp4" "$url" 2>/dev/null)
      fi
      code=${code:-000}; said=$(tr 'A-Z' 'a-z' < "tmp/$name.got" 2>/dev/null | head -c 2000)
      case "$code" in
        2??) mv "tmp/$name.got" "tmp/$name.json"; rm -f "tmp/$name.m4a";;
        *) rm -f "tmp/$name.got"
           case "$code|$said" in
             402\|*|*quota*|*credit*|*balance*|*billing*|*payment*) die "Your $who account is out of credit · add credit there, then try again";;
             401\|*|403\|*) die "$who didn't accept your key · add it again in Creatives › Who pays";;
             429\|*) die "$who is busy or your key's rate limit is reached · try again in a minute";;
             000\|*) die "$who couldn't be reached · check the internet connection";;
             *) die "$who couldn't write down what was said (error $code) · try again";;
           esac;;
      esac
    fi
    LC_ALL=C awk -v off="$from" -f recipe/heard.awk "tmp/$name.json" >> words.tsv
  done < tmp/hear.csv
}

src() { f=$(ls in/source.* 2>/dev/null | head -1); [ -n "$f" ] || die "no recording in in/"; echo "$f"; }

# The recording's words with their times: words.tsv (start, end, word) and transcript.txt (one sentence a line).
listen() {
  [ -s transcript.txt ] && { echo "already listened"; return; }
  f=$(src); note 30 "Listening to the recording"
  "$FFPROBE" -v error -select_streams v:0 -show_entries stream=width,height,r_frame_rate:stream_side_data=rotation:format=duration -of default=nw=1 "$f" > tmp/probe.txt 2>/dev/null
  "$FFMPEG" -v error -y -i "$f" -vn -ac 1 -ar 16000 -c:a pcm_s16le tmp/audio.wav || die "The recording has no sound we can read"
  dur=$("$FFPROBE" -v error -show_entries format=duration -of csv=p=0 tmp/audio.wav)
  "$FFMPEG" -hide_banner -nostats -i tmp/audio.wav -af silencedetect=noise=-32dB:d=0.25 -f null - 2>&1 | grep -E 'silence_(start|end)' > tmp/silence.txt
  cuts=$(awk -v dur="$dur" -f recipe/cuts.awk tmp/silence.txt)
  if [ -n "${HEAR_WITH:-}" ]; then
    hear "$dur" "$cuts"
  else
    # Each piece starts 2 seconds early (the speech tool needs a run-up); words before the piece's own start are dropped.
    rm -f tmp/c[0-9]*.wav tmp/chunks.csv; prev=0; k=0
    for c in $(printf '%s' "$cuts" | tr ',' ' ') "$dur"; do
      name=$(printf 'c%04d.wav' "$k"); from=$(awk -v p="$prev" 'BEGIN{x=p-2; if(x<0)x=0; printf "%.3f", x}')
      "$FFMPEG" -v error -y -ss "$from" -to "$c" -i tmp/audio.wav -c:a pcm_s16le "tmp/$name" </dev/null || die "couldn't split the sound"
      echo "$name,$from,$prev" >> tmp/chunks.csv; prev=$c; k=$((k + 1))
    done
    ( cd tmp && "$SPEECH" --tokens="$MODEL/tokens.txt" --encoder="$MODEL/encoder.int8.onnx" --decoder="$MODEL/decoder.int8.onnx" --joiner="$MODEL/joiner.int8.onnx" \
        --model-type=nemo_transducer --num-threads=4 c[0-9]*.wav > speech.out 2>&1 ) || die "The speech tool stopped"
    grep '^{' tmp/speech.out > tmp/speech.json
    awk -f recipe/words.awk tmp/chunks.csv tmp/speech.json > words.tsv
  fi
  if [ ! -s words.tsv ]; then
    [ -f in/quiet-ok ] || die "No speech was heard in the recording"
    echo "(nobody speaks in this video)" > transcript.txt; rm -f tmp/c[0-9]*.wav tmp/audio.wav; echo "no speech was heard"; return
  fi
  awk -F'\t' 'BEGIN{s=-1} {if(s<0)s=$1; line=line (line==""?"":" ") $3; e=$2; k++; if($3 ~ /[.!?]["'"'"')]?$/ || k>=60){printf "[%.1f-%.1f] %s\n",s,e,line; line=""; s=-1; k=0}} END{if(line!="")printf "[%.1f-%.1f] %s\n",s,e,line}' words.tsv > transcript.txt
  rm -f tmp/c[0-9]*.wav tmp/h[0-9]*.m4a tmp/audio.wav
  echo "listened: $(wc -l < transcript.txt | tr -d ' ') sentences, $dur seconds"
}

# Stills to look at: one every N seconds (at most 40), 640 wide, named by their second.
frames() {
  num "$1"; f=$(src); note 55 "Looking at the picture"
  rm -f frames/every-*.jpg
  "$FFMPEG" -v error -y -i "$f" -vf "fps=1/$1,scale=640:-2" -frames:v 40 -q:v 5 frames/every-%03d.jpg || die "couldn't read the picture"
  i=0; for p in frames/every-*.jpg; do [ -e "$p" ] || continue; t=$(awk -v i="$i" -v n="$1" 'BEGIN{printf "%05d", i*n + n/2}'); mv "$p" "frames/at-$t.jpg"; i=$((i + 1)); done
  ls frames/at-*.jpg
}
frame() {
  num "$1"; f=$(src); t=$(awk -v t="$1" 'BEGIN{printf "%05d", t}')
  "$FFMPEG" -v error -y -ss "$1" -i "$f" -vf "scale=640:-2" -frames:v 1 -q:v 4 "frames/at-$t.jpg" || die "no picture at $1"
  echo "frames/at-$t.jpg"
}
# Where the picture changes (a reference ad's shots): shots.tsv (second) and a still of each shot.
shots() {
  f=$(src); note 55 "Finding each shot"
  "$FFMPEG" -hide_banner -nostats -i "$f" -vf "select='gt(scene,0.32)',showinfo" -an -f null - 2>&1 | sed -n 's/.*pts_time:\([0-9.]*\).*/\1/p' | awk 'BEGIN{print "0"; last=0} $1-last>=0.6 {print $1; last=$1}' | head -40 > shots.tsv
  rm -f frames/shot-*.jpg; i=0
  while read -r t; do i=$((i + 1)); "$FFMPEG" -v error -y -ss "$(awk -v t="$t" 'BEGIN{print t+0.4}')" -i "$f" -vf "scale=640:-2" -frames:v 1 -q:v 4 "frames/shot-$(printf %02d $i).jpg" </dev/null; done < shots.tsv
  echo "shots: $(wc -l < shots.tsv | tr -d ' ')"; ls frames/shot-*.jpg
}

# One finished clip from the approved plan: make/clip-N.tsv (start, end, zoom per kept piece), make/clip-N.env (size and
# where the speaker is), make/clip-N.ass (captions). Writes out/clip-N.mp4, its cover and a three-frame check picture.
make_clip() {
  n=$1; case "$n" in ''|*[!0-9]*) die "clip number";; esac
  [ -s "make/clip-$n.tsv" ] || die "clip $n isn't in the approved plan"
  f=$(src); . "make/clip-$n.env"      # W H CX
  total=$(ls make/clip-*.tsv | wc -l | tr -d ' ')
  note "$((40 + 50 * (n - 1) / total))" "Making clip $n of $total"
  [ -s "make/clip-$n.ass" ] && subs=1 || subs=0
  awk -F'\t' -v W="$W" -v H="$H" -v CX="$CX" -v subs="$subs" -v ass="make/clip-$n.ass" -f recipe/filter.awk "make/clip-$n.tsv" > "tmp/filter-$n.txt"
  "$FFMPEG" -v error -y -i "$f" -filter_complex_script "tmp/filter-$n.txt" -map "[v]" -map "[a]" \
    -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p -r 30 -c:a aac -b:a 160k -ar 48000 -movflags +faststart "out/clip-$n.tmp.mp4" || die "Clip $n couldn't be made"
  mv "out/clip-$n.tmp.mp4" "out/clip-$n.mp4"
  d=$("$FFPROBE" -v error -show_entries format=duration -of csv=p=0 "out/clip-$n.mp4")
  "$FFMPEG" -v error -y -ss 1 -i "out/clip-$n.mp4" -frames:v 1 -vf "scale=540:-2" -q:v 4 "out/clip-$n.jpg"
  "$FFMPEG" -v error -y -i "out/clip-$n.mp4" -vf "select='eq(n\,30)+eq(n\,$(awk -v d="$d" 'BEGIN{printf "%d", d*15}'))+eq(n\,$(awk -v d="$d" 'BEGIN{printf "%d", d*30-45}'))',scale=360:-2,tile=3x1" -frames:v 1 -q:v 4 "out/clip-$n-check.jpg" 2>/dev/null
  echo "out/clip-$n.mp4 ($d seconds) · look at out/clip-$n-check.jpg"
}
# Move the picture so the speaker sits in the middle (0 = far left, 0.5 = centre, 1 = far right), then make it again.
reframe() {
  n=$1; case "$n" in ''|*[!0-9]*) die "clip number";; esac; num "$2"
  [ -s "make/clip-$n.env" ] || die "clip $n isn't in the approved plan"
  [ -f "make/clip-$n.reframed" ] && die "clip $n was already reframed once"
  cx=$(awk -v x="$2" 'BEGIN{if(x<0)x=0; if(x>1)x=1; printf "%.3f", x}')
  . "make/clip-$n.env"; printf 'W=%s\nH=%s\nCX=%s\n' "$W" "$H" "$cx" > "make/clip-$n.env"; : > "make/clip-$n.reframed"
  make_clip "$n"
}
# Pieces made elsewhere (in/piece-01.mp4 …) joined into one recording.
join_pieces() {
  ls in/piece-*.mp4 >/dev/null 2>&1 || die "no pieces to join"
  note 20 "Joining the pieces"; : > tmp/join.txt
  # By number: with 100 pieces or more, piece-100 would sort before piece-11.
  for p in $(ls in/piece-*.mp4 | sort -t- -k2 -n); do
    "$FFMPEG" -v error -y -i "$p" -vf "scale=1080:1920:force_original_aspect_ratio=increase,crop=1080:1920,fps=30,setsar=1" -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -c:a aac -ar 48000 -ac 2 "tmp/$(basename "$p")" || die "a piece couldn't be read"
    echo "file '$(basename "$p")'" >> tmp/join.txt
  done
  "$FFMPEG" -v error -y -f concat -safe 0 -i tmp/join.txt -c copy in/source.mp4 || die "the pieces couldn't be joined"
  echo "in/source.mp4"
}
say_line() { t=$(printf '%s' "$*" | tr -d '|\n\r' | cut -c1-80); [ -n "$t" ] && note "-" "$t"; echo ok; }

step=${1:-}; [ $# -gt 0 ] && shift
case "$step" in
  tools) tools;;
  listen) { [ -x "$FFMPEG" ] && { [ -n "${HEAR_WITH:-}" ] || [ -x "$SPEECH" ]; }; } || tools; listen;;
  frames) frames "${1:-}";;
  frame) frame "${1:-}";;
  shots) shots;;
  cut) make_clip "${1:-}";;
  reframe) reframe "${1:-}" "${2:-}";;
  join) [ -x "$FFMPEG" ] || tools; join_pieces;;
  say) say_line "$@";;
  list) cat make/list.txt 2>/dev/null || die "nothing to make yet";;
  ok) case "${1:-}" in ''|*[!0-9]*) die "clip number";; esac; n=$1; shift
      [ -s "out/clip-$n.mp4" ] || die "clip $n isn't made yet"
      printf '%s\n' "$(printf '%s' "$*" | tr -d '|\n\r' | cut -c1-160)" > "out/clip-$n.ok"; echo saved;;
  *) printf 'STOP: unknown step: %s\n' "$step" >&2; exit 2;;
esac
