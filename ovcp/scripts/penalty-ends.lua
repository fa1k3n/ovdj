-- Tells that a player is soon back from the penalty box.
return {
  name = { en = "A penalty ends", sv = "En utvisning tar slut" },
  about = {
    en = "Says so some seconds before a player is back on the ice. The penalties come from OVR, whose clock can be some seconds late; without OVR nothing is told.",
    sv = "Säger till några sekunder innan en spelare är tillbaka på isen. Utvisningarna kommer från OVR, vars klocka kan vara några sekunder sen; utan OVR sägs inget.",
  },
  line = { en = "{before} before", sv = "{before} före" },
  params = {
    before = { type = "seconds", min = 5, max = 60, default = 10, order = 1, label = { en = "This long before", sv = "Så här långt före" } },
    deck = { type = "toggle", default = true, order = 20, label = { en = "On the Stream Deck's alert key too", sv = "Även på Stream Decks larmknapp" } },
    chime = { type = "toggle", default = false, order = 21, label = { en = "A soft chime in the headphones", sv = "Ett mjukt pling i hörlurarna" } },
  },
  run = function(p)
    local plan = 0
    local told = {} -- by penalty: whose, and when it ends

    local function key(one)
      return (one.side or "") .. (one.number or "bench") .. "-" .. one.ends
    end

    local function tell(one, left)
      told[key(one)] = true
      local who = one.number and ("#" .. one.number .. " ") or ""
      local side = one.side == "home" and { en = "home", sv = "hemma" } or one.side == "away" and { en = "away", sv = "borta" } or { en = "", sv = "" }
      ovdj.alert({
        id = key(one),
        text = { en = "Player back: " .. who .. side.en, sv = "Spelare tillbaka: " .. who .. side.sv },
        ends = left,
        deck = p.deck,
        chime = p.chime,
      })
    end

    ovdj.on("clock", function(e)
      plan = plan + 1
      local is = plan
      if e.running == false then
        return
      end
      for _, one in ipairs(ovdj.state().penalties) do
        if not told[key(one)] then
          if one.left <= p.before then
            tell(one, one.left)
          elseif one.left - p.before <= 15 then
            ovdj.after((one.left - p.before) * 1000, function()
              if plan ~= is or told[key(one)] then
                return
              end
              -- a goal may have ended it meanwhile
              for _, now in ipairs(ovdj.state().penalties) do
                if key(now) == key(one) then
                  tell(one, p.before)
                end
              end
            end)
          end
        end
      end
    end)
  end,
}
