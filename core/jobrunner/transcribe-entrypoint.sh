#!/bin/bash
# The cage's one job: listen to /job/input.wav (read-only),
# write the words and the CPU measure into /job/out.
set -u
TIMEFORMAT=$'%3R\t%3U\t%3S'
{ time whisper-cli -m /models/ggml-base.en.bin -f /job/input.wav \
    -otxt -of /job/out/result -np 2>/job/out/whisper.log; } 2>/job/out/time.raw
code=$?
awk -F'\t' '{printf "real %s\nuser %s\nsys %s\n", $1, $2, $3}' /job/out/time.raw > /job/out/time.txt
# whisper-cli writes result.txt.txt when -of names a file with no extension handling we want; normalise:
if [ -f /job/out/result.txt.txt ]; then mv /job/out/result.txt.txt /job/out/result.txt; fi
exit $code
