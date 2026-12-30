# Train a better network

The network in `web/getup-net.bin` corrects the muscles while a body gets up. It has 46 KB and learned on ordinary processors, without a graphics card. If yours is better, it becomes the standard one, with your name in the table below.

## Where help is needed most

- **Snow and ice.** Only about half of the falls end on the feet, see the table in the [README](../README.md).
- **Other bodies:** 110 kg and more, old and drunk characters, children.
- **Things to hold on to.** The network can feel and use its hands (`Holds::sense` in `core/src/rise/hold.rs`), but it never learned to.

## Train

```sh
cargo run --release --example train -- --workers 8 --steps 16 --dir target/train/mine
```

It goes on from the network in the repository. Give `--start FILE` for another one, and the same `--dir` with more `--steps` to continue a run. 64 steps took about two and a half hours on ten cores. `result.bin` in that folder is what comes out.

Try something, not only more hours: another reward, another mix of grounds (`COURSE` in `core/examples/train.rs`), more falls per step, another start. Ideas that did not work are welcome too, write them down in an issue.

## Measure it yourself

```sh
./run.sh --build
node scripts/network-table.mjs target/train/mine/result.bin
```

This throws the same body to the same 48 falls on every ground, once with the network of the repository and once with yours. Take another number for other falls: `node scripts/network-table.mjs target/train/mine/result.bin 7`. With 48 falls, a difference of two or three is chance.

## Send it in

Open a pull request with

1. your `result.bin` in place of `web/getup-net.bin`,
2. the changes to the training code, if there are any, and the command you used,
3. the table from above for three different numbers.

## How it is judged

We run the same exam with falls that nobody has seen before, on all grounds and with the normal, the old and the heavy body. A network is taken if it gets up more often overall and is not clearly worse on any ground. So it does not help to train for the falls in the table. You need not be trusted, and neither do we: once the result is in, the number of the exam is published and everybody can repeat it.

The file has to keep its form (`YATMAZ09`), it is only numbers and is never run as a program. If you change what goes in or comes out, say so, because then the core has to change with it.

## Networks so far

| Date | By | Flat | Snow | Mud | Sand | Water | Ice |
|---|---|---|---|---|---|---|---|
| December 2026 | the project | 45 | 23 | 45 | 46 | 46 | 26 |
| | *without a network* | 34 | 5 | 16 | 18 | 44 | 12 |

Of 48 falls each, the normal body.
