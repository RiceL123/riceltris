# Cold Clear 2

Cold Clear 2 is a modern Tetris versus bot and a complete rewrite and evolution
of [Cold Clear](https://github.com/MinusKelvin/cold-clear). It implements the
[Tetris Bot Protocol](https://github.com/tetris-bot-protocol/tbp-spec) for
interaction with a frontend, such as [Quadspace](https://github.com/SoRA-X7/Quadspace).

## Technical Features

- Column-major bitboards
- Multithreaded search
- Transposition-aware game tree
- MCTS-inspired tree expansion

## License

Cold Clear 2 is licensed under either [Apache License Version 2.0](LICENSE-APACHE)
or [MIT License](LICENSE-MIT), at your option.

---
Vendored into riceltris from https://github.com/MinusKelvin/cold-clear-2 at
commit ed8b193 (MIT OR Apache-2.0). Local changes: `tbp` module and `BotConfig` made public, optional per-move `node_limit`, worker shutdown on quit, serializable TBP frontend messages, single-threaded `InlineBot` driver so
the bot can be driven in-process, CLI binary / bench / profiler-server removed.

The search was then rewritten for speed, and makes the same decisions as the original: move generation works on whole
columns of bits, the tree is plain arrays with one hash index per layer, and one thread searches under one lock. It also
stops once nearly every line of play ends in a loss, where it used to run for ever.
