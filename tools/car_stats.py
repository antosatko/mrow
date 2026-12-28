"""Sums up drives.txt (crates/mrow-gameplay/src/race/ledger.rs): how each car does in races.

Usage: python tools/car_stats.py [FILE]   (default: the player's own data folder)
"""

import os
import sys
from collections import defaultdict
from pathlib import Path


def main():
    default = Path(os.environ.get("APPDATA", ".")) / "Mrow" / "data" / "drives.txt"
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else default
    if not path.exists():
        sys.exit(f"No races kept yet in {path}")
    player, rival = defaultdict(list), defaultdict(list)
    for line in path.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) != 8:
            continue
        race, who, car, _, seconds, place, result, left = parts
        entry = (race.split("@")[0], float(seconds), place, result, float(left))
        (player if who == "player" else rival)[car].append(entry)
    print("Player's car   races  gold silver bronze  none/lost")
    for car, drives in sorted(player.items()):
        count = [sum(d[3] == medal for d in drives) for medal in ("gold", "silver", "bronze")]
        print(f"{car:<14}{len(drives):>6}{count[0]:>6}{count[1]:>7}{count[2]:>7}{len(drives) - sum(count):>11}")
    print("Rival's car    races  ahead%   out%  metres left at the end")
    for car, drives in sorted(rival.items()):
        share = lambda result: 100 * sum(d[3] == result for d in drives) / len(drives)
        left = sum(d[4] for d in drives) / len(drives)
        print(f"{car:<14}{len(drives):>6}{share('ahead'):>8.0f}{share('out'):>7.0f}{left:>24.0f}")


main()
