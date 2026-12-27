*** Settings ***
Documentation     The arena's scoreboard on an input of the Engine computer (#533), here a file that says whether its clock runs. A
...               real ovdj-engine reads it, and the clock and the music follow.
Resource          ../resources/common.resource
Suite Setup       Start With A Scoreboard
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Scoreboard
    Wire A Scoreboard
    Start OV DJ Desktop

The Lane Should Be
    [Documentation]    What is heard on Break music's lane, as JSON.
    [Arguments]    ${clip}
    Wait Until Keyword Succeeds    5s    100ms    The Lane Is    ${clip}

The Lane Is
    [Arguments]    ${clip}
    ${lane}=    Other Client Reads    INFO 1-20
    ${is}=    Evaluate    json.dumps((json.loads($lane)["foreground"] or {}).get("clip"))    json
    Should Be Equal    ${is}    ${clip}

*** Test Cases ***
Setup Offers The Scoreboard And Says What It Does
    [Tags]    DC-175    RP-205
    Go To Setup    game
    # the only one in default.toml, so it feeds the game time from the first start
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock stands
    Take Screenshot    scoreboard-setup
    The Scoreboard    1
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock runs
    The Scoreboard    ?
    Text Should Be    feed-gametime-state    No signal from the scoreboard
    The Scoreboard    0
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock stands

Music Plays When Play Stops And Fades Out When It Starts
    [Tags]    RP-205    RP-206
    Other Client Sends    LOADBG 1-20 pause/organ-loop
    ${reply}=    Other Client Sends    AUTOMATION ADD play-stops PARAMS {"lane":"1-20","wait":0,"fade":0}
    Should Start With    ${reply}    20
    The Scoreboard    1
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock runs
    The Lane Should Be    null
    The Scoreboard    0
    The Lane Should Be    "pause/organ-loop"
    The Scoreboard    1
    The Lane Should Be    null

By Hand The Input Is Not Heard
    [Tags]    DC-175    RP-205
    Click    feed-gametime-off
    Should Not Be Visible    feed-gametime-state
    The Scoreboard    0
    Click    feed-gametime-gpio
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock stands
