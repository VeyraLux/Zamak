import itertools
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

for line in lines_of(text):
    print(''.join(f'{ch}{len(list(run))}' for ch, run in itertools.groupby(line)))
