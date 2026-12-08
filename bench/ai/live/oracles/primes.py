import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

n = int(sys.argv[1])
sieve = bytearray([1]) * (n + 1)
sieve[:2] = bytearray(min(2, n + 1))
for i in range(2, int(n ** 0.5) + 1):
    if sieve[i]:
        sieve[i * i::i] = bytearray(len(range(i * i, n + 1, i)))
primes = [i for i in range(n + 1) if sieve[i]]
print(len(primes))
print(primes[-1] if primes else 'none')
