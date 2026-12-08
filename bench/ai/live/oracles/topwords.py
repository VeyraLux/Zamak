import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')
args = sys.argv[1:]
if len(args) != 1 or not re.fullmatch(r'[0-9]+', args[0]) or int(args[0]) == 0:
    print('usage: topwords N', file=sys.stderr)
    sys.exit(2)
n = int(args[0])
counts = {}
for word in re.findall(r'[A-Za-z]+', sys.stdin.buffer.read().decode('utf-8')):
    word = word.lower()
    counts[word] = counts.get(word, 0) + 1
# dict keeps first-appearance order and sorted() is stable, so ties stay in that order.
for word, count in sorted(counts.items(), key=lambda item: -item[1])[:n]:
    print(f'{count} {word}')
