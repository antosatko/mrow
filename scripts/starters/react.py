"""Listen and act: follow the game's events and answer them as they come."""

from mrow_game import connect

SECONDS = 30

game = connect()
game.teleport("road")
game.drive(throttle=1)
hits = 0
for event in game.events(SECONDS):
    match event["event"]:
        case "hit":
            hits += 1
            print(f"hit {hits}: {event['impact']} m/s; backing off")
            game.drive(throttle=-1, steer=0.5, seconds=1.5)
            game.do("repair")
            game.drive(throttle=1)
        case "error" | "exit":
            raise SystemExit(f"{event}")
game.drive()
print(f"{hits} hits in {SECONDS} s")
