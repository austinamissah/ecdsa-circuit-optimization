# Toy contest results: x*y mod 251, 63,001 inputs, all checked

## 1. Changing the algorithm against tuning it

| circuit | Toffoli | wires | score | change | failing inputs of 63,001 |
| --- | --- | --- | --- | --- | --- |
| textbook adder | 1632 | 63 | 102,816 |  | 0 |
| a better adder (Cuccaro) | 956 | 54 | 51,624 | -49.8% | 0 |
| cancel neighboring identical gates | 880 | 54 | 47,520 | -7.9% | 0 |
| share one helper register | 1008 | 45 | 45,360 | -4.5% | 0 |
| delete the gates proven never to fire | 918 | 45 | 41,310 | -8.9% | 0 |

Price check for the shared register: before it, one wire is worth 880 / 54 = 16.3 Toffoli. Sharing removes 9 wires, worth 147 Toffoli, and costs 128.

## 2. Gates that never fire in a sample

The circuit has 1008 Toffoli gates. Checked on all inputs, 90 of them never fire.

| inputs sampled | gates that never fired | of which truly dead | failing inputs after deleting them | failures per 256 shots |
| --- | --- | --- | --- | --- |
| 32 | 171.9 | 90 | 15,365 | 62.43 |
| 64 | 136.7 | 90 | 8,311 | 33.77 |
| 128 | 117.0 | 90 | 4,533 | 18.42 |
| 256 | 99.1 | 90 | 1,638 | 6.66 |
| 512 | 92.0 | 90 | 345 | 1.40 |
| 1024 | 90.1 | 90 | 9 | 0.04 |
| 4096 | 90.0 | 90 | 0 | 0.00 |

Each row is the average of 20 random samples.

## 3. Spending an error budget

The last comparison in each of the 8 steps can look at fewer bits. That saves Toffoli and makes some inputs fail. The same number of Toffoli is saved two ways: the same width at every step, or one bit at a time wherever it adds the fewest failures.

| Toffoli saved | uniform widths: failures per 256 shots | chosen per step: failures per 256 shots | widths chosen |
| --- | --- | --- | --- |
| 16 | 1.82 | 0.00 | 1 9 9 9 9 9 9 9 |
| 32 | 4.96 | 1.70 | 0 6 7 8 8 9 9 9 |
| 48 | 9.87 | 5.04 | 0 6 6 7 7 8 7 7 |
| 64 | 21.75 | 12.78 | 0 5 6 5 6 6 6 6 |

## 4. The cost of finding a passing seed

The test is 256 inputs drawn from a hash of the circuit and a seed. A circuit that fails a fraction f of all inputs passes a given seed with probability (1 - f)^256, so the expected number of seeds to try is the inverse of that, close to e^λ.

| circuit | λ (failures per 256 shots, exact) | e^λ | seeds expected, exact | seeds needed, average of 300 searches |
| --- | --- | --- | --- | --- |
| per-step widths, 16 Toffoli saved | 0.00 | 1.0 | 1.0 | 1.0 |
| uniform width 8 | 1.82 | 6.1 | 6.2 | 6.3 |
| per-step widths, 48 Toffoli saved | 5.04 | 154.3 | 162.2 | 152.8 |
| uniform width 7 | 4.96 | 142.2 | 149.3 | 137.2 |

## 5. Paired against unpaired comparison

Circuit B is circuit A with one comparison one bit narrower. On all inputs B has 0.504 more failures per 256 shots. Each estimate below uses 40 tests of 256 inputs per circuit, repeated 300 times.

| comparison | mean estimate | spread of the estimate (sd) | true difference |
| --- | --- | --- | --- |
| unpaired: A and B on different inputs | 0.504 | 0.280 | 0.504 |
| paired: A and B on the same inputs | 0.514 | 0.102 | 0.504 |

The paired estimate is 2.7 times tighter, which an unpaired test would need 8 times as many inputs to match.

Run time 87 s.
