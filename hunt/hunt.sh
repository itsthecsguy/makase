for s in 1 13 21 22; do timeout 400 python3 tools/typing-check.py "$NEW" --seconds 240 --seed $s & [ $s = 13 ] && wait; done; wait
