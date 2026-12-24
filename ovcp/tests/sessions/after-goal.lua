-- For the session files: a goal plays a lane, and what its song leads to.
return {
  name = "After a goal",
  params = {
    goal = { type = "lane" },
    side = { type = "choice", of = { "home", "away" }, default = "home" },
    back = { type = "lane", optional = true },
    wait = { type = "seconds", default = 1 },
  },
  run = function(p)
    ovdj.on("goal", function(e)
      if e.side == p.side then
        ovdj.play(p.goal)
      end
    end)
    ovdj.on("song_end", function(e)
      if e.lane == p.goal and p.back then
        ovdj.log(e.why)
        ovdj.after(p.wait * 1000, function()
          ovdj.play(p.back)
        end)
      end
    end)
  end,
}
