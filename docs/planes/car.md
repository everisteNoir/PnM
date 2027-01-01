# Car

A place has a direction too, and only some ways go from one place to the next. A car is a point, the middle of its rear axle, with a heading. It goes straight on or turns, never more sharply than on its **turning circle**, and never sideways. So two cars that stand side by side are far from each other, though there is hardly any room between them.

The turning circle has the radius `r`, and is set by the slider, from 0 to 3. With `r = 0` a car turns where it stands. Then every way is straight and the distance is that of Euclid.

## Tools

| Tool | What it makes |
|---|---|
| Car | A car on a point, looking to the right. Drag the point to move it, and pull its front to turn it. On one point stands one car |
| Shortest way | From one car to another, with its length. Where there is no car yet one is put there. A point can be put on the way, and runs along it |
| In reach | Every place where a car can be after a drive of at most some length, however it then stands. Pull the border for another length |
| Length | Of a way, or of the drive that a region is for |

In the order of picking, as objects of the engine:

| Object | Kind | Picked |
|---|---|---|
| Car | `built`, `{"what": "car", "of": [1], "numbers": [0.5]}` | a point. The number is the heading, in radians anticlockwise from the x-axis |
| Shortest way | `built`, `{"what": "drive", "of": [2, 4], "numbers": []}` | the car that drives, the car it ends as |
| In reach | `built`, `{"what": "in_reach", "of": [2], "numbers": [2.5]}` | a car. The number is the length, 1000 at most |

## The gears

`{"car": {"circle": 1, "reverse": false}}`: `circle` is the radius `r`, and `reverse` says whether cars can go backwards too.

**Forwards only.** The shortest way has at most three stretches (Dubins 1957): an arc, a straight stretch and an arc, or three arcs with more than half a turn in the middle. There and back are not equally long. Turning round on the spot takes `7πr/3`.

**With reverse.** The shortest way has at most five stretches and two changes of gear (Reeds and Shepp 1990). It is never longer than forwards only, and as long back as it was there. Turning round on the spot takes `πr`, in three arcs of 60°.

The engine has a closed formula for each kind of way, and tries all of them. Each is driven to see that it arrives, and the shortest is taken. When a car is turned or moved another kind can become the shortest. Then the way jumps, and forwards only its length can jump too.

## What is in reach

Forwards only the border is made of two turning circles and of the ends of ways with an arc and a straight stretch. What is inside of a turning circle is reached last, by turning away from it first. So for some lengths the region has holes, and for a length of a little over `2πr` they are gone.

With reverse the region has neither holes nor a side that is left out. It is wide to the front and to the back, and narrow to the sides, for a car gets there only by going to and fro. A short drive of the length `s` goes about `s` to the front, and only about `s²/4r` to the side.

## In space

The heading is the height. A car that looks along the x-axis stands half-way up, one turn to the left is at the top, and the top is the floor again. So a way that leaves there comes in at the other end. An arc climbs or falls as steeply as the turning circle allows, and a straight stretch is level. The shadows of the ways and the regions lie on the floor. This is the space in which a car really moves. At each place of it only the directions of one upright plane are open to it, and still it gets everywhere.

## What is left out

- Lines, circles, angles, areas and intersections, and export to GeoGebra.
- Obstacles, and the size of the car: it is drawn equally large however near one looks, as a sign for a place with a direction.
- Speed: a real car steers gradually, and has to stop to change gear.
