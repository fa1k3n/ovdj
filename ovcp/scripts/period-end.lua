-- When a period ends, the intermission's lane takes over from what plays.
return {
  name = { en = "Intermission music when a period ends", sv = "Pausmusik när en period tar slut" },
  about = {
    en = "When a period ends, by OVR or by hand, this lane takes over from what plays on its bus, or starts.",
    sv = "När en period tar slut, enligt OVR eller för hand, tar det här spåret över från det som spelas på bussen, eller startar.",
  },
  line = { en = "{to}", sv = "{to}" },
  params = {
    to = { type = "lane", label = { en = "Lane", sv = "Spår" }, order = 1 },
    wait = { type = "seconds", max = 120, default = 0, label = { en = "Wait first", sv = "Vänta först" }, order = 2 },
    length = { type = "seconds", max = 30, default = 4, label = { en = "Crossfade", sv = "Övertoning" }, order = 3 },
    last = { type = "toggle", default = false, label = { en = "After the last period too", sv = "Även efter sista perioden" }, order = 4 },
  },
  run = function(p)
    local function take_over()
      local lanes = ovdj.state().lanes
      if lanes[p.to].state == "playing" then
        return
      end
      for lane, is in pairs(lanes) do
        if is.bus == lanes[p.to].bus and is.state == "playing" then
          ovdj.handover(lane, p.to, "crossfade", p.length)
          return
        end
      end
      ovdj.play(p.to)
    end
    ovdj.on("period_end", function(e)
      if not e.last or p.last then
        ovdj.after(p.wait * 1000, take_over)
      end
    end)
    ovdj.on("run", take_over)
  end,
}
