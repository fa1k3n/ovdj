-- An alert with words of your own: at a time of the day, or at a moment of a period. Copy it to make one of your own.
return {
  name = { en = "An alert of your own", sv = "Ett eget larm" },
  about = {
    en = "Your own words, at a time of the day or when so much is left of a period. The alert comes a little before and counts down to it.",
    sv = "Dina egna ord, vid ett klockslag eller när så mycket är kvar av en period. Larmet kommer lite före och räknar ner till det.",
  },
  line = "{text}",
  params = {
    text = { type = "text", order = 1, label = { en = "What it says", sv = "Vad det säger" } },
    at = {
      type = "choice", of = { "time", "period" }, default = "time", order = 2,
      label = { en = "When", sv = "När" },
      labels = { time = { en = "At a time", sv = "Vid ett klockslag" }, period = { en = "In a period", sv = "I en period" } },
    },
    time = { type = "time", optional = true, order = 3, when = { at = "time" }, label = { en = "Time", sv = "Klockslag" } },
    period = { type = "number", min = 1, max = 9, default = 1, order = 4, when = { at = "period" }, label = { en = "Period", sv = "Period" } },
    left = { type = "seconds", max = 3600, default = 600, order = 5, when = { at = "period" }, label = { en = "When this much is left of it", sv = "När så här mycket är kvar av den" } },
    before = { type = "seconds", min = 5, max = 1800, default = 60, order = 6, label = { en = "It comes this long before", sv = "Det kommer så här långt före" } },
    deck = { type = "toggle", default = true, order = 20, label = { en = "On the Stream Deck's alert key too", sv = "Även på Stream Decks larmknapp" } },
    chime = { type = "toggle", default = false, order = 21, label = { en = "A soft chime in the headphones", sv = "Ett mjukt pling i hörlurarna" } },
  },
  run = function(p)
    local plan = 0
    local told = false

    local function tell(left)
      told = true
      ovdj.alert({ id = "own", text = p.text, ends = left, deck = p.deck, chime = p.chime })
    end

    -- `left`: how long until the moment itself. `set`: the computer's clock was set, so what was said counts to another time.
    local function look(left, soon, set)
      plan = plan + 1
      local is = plan
      if set and told then
        told = false
        ovdj.alert({ id = "own" })
      end
      if left <= 0 or left > p.before + soon then
        told = false
      elseif told then
        return
      elseif left <= p.before then
        tell(left)
      else
        ovdj.after((left - p.before) * 1000, function()
          if plan == is then
            tell(p.before)
          end
        end)
      end
    end

    -- a shortcut: now
    ovdj.on("run", function()
      ovdj.alert({ text = p.text, deck = p.deck, chime = p.chime })
    end)

    if p.at == "period" then
      ovdj.on("clock", function(e)
        if e.period == p.period and e.left and e.running ~= false then
          look(e.left - p.left, 15)
        end
      end)
    elseif p.time then
      local function now(set)
        local left = tonumber(string.sub(p.time, 1, 2)) * 3600 + tonumber(string.sub(p.time, 4, 5)) * 60 - ovdj.state().wall
        look(left < -43200 and left + 86400 or left, 61, set)
      end
      ovdj.on("time", function(e)
        now(e.set)
      end)
      now()
    end
  end,
}
