-- Music while the play stands still: a lane starts when the game clock stops, and all fades out when it starts again.
return {
  name = { en = "Music when play stops", sv = "Musik när spelet stannar" },
  about = {
    en = "In-game, this lane plays when the game clock stops, and the music on its bus fades out when the clock starts again. It needs a clock that says at once when it stops: the arena's scoreboard on an input, or the clock started by hand. OVR does not say it.",
    sv = "In-game, spåret spelas när matchklockan stannar, och musiken på dess buss tonas ut när klockan startar igen. Det kräver en klocka som genast säger när den stannar: arenans matchklocka på en ingång, eller klockan som startas för hand. OVR säger det inte.",
  },
  line = { en = "{lane}", sv = "{lane}" },
  params = {
    lane = { type = "lane", order = 1, label = { en = "Lane", sv = "Spår" } },
    play = { type = "toggle", default = true, order = 2, label = { en = "Play it when play stops", sv = "Spela det när spelet stannar" } },
    wait = { type = "seconds", max = 30, default = 1, order = 3, when = { play = true }, label = { en = "Wait first", sv = "Vänta först" } },
    stop = { type = "toggle", default = true, order = 4, label = { en = "Fade out when play starts", sv = "Tona ut när spelet startar" } },
    fade = { type = "seconds", max = 10, default = 1, order = 5, when = { stop = true }, label = { en = "Fade", sv = "Uttoning" } },
  },
  run = function(p)
    local runs = ovdj.state().running
    local plan = 0 -- one higher, and what waits for its time does not come

    -- The lanes heard on the same bus.
    local function heard()
      local lanes, out = ovdj.state().lanes, {}
      for lane, is in pairs(lanes) do
        if lanes[p.lane] and is.bus == lanes[p.lane].bus and is.state == "playing" then
          out[#out + 1] = lane
        end
      end
      return out
    end

    ovdj.on("clock", function(e)
      local was = runs
      runs = e.running
      if runs == was then
        return
      end
      plan = plan + 1
      if runs == true and p.stop then
        for _, lane in ipairs(heard()) do
          ovdj.fade(lane, p.fade)
        end
      elseif runs == false and was == true and p.play and e.period > 0 and e.left ~= 0 then
        -- a period that is over is an intermission, which has scripts of its own
        local is = plan
        ovdj.after(p.wait * 1000, function()
          -- what somebody started meanwhile plays on
          if plan == is and #heard() == 0 then
            ovdj.play(p.lane)
          end
        end)
      end
    end)
  end,
}
