import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

counts = {}
for word in text.split():
    word = word.lower()
    counts[word] = counts.get(word, 0) + 1
# dict keeps first-appearance order and sorted() is stable, so ties stay in that order.
for word, count in sorted(counts.items(), key=lambda item: -item[1])[:3]:
    print(count, word)
