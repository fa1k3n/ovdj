*** Settings ***
Documentation     The arena's scoreboard on an input of the Engine computer (#533), here a file that says whether its clock runs. A
...               real ovdj-engine reads it, and the clock follows.
Resource          ../resources/common.resource
Suite Setup       Start With A Scoreboard
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Scoreboard
    Wire A Scoreboard
    Start OV DJ Desktop

The Lane Should Be
    [Documentation]    What is heard on the lane 1-20, as JSON.
    [Arguments]    ${clip}
    Wait Until Keyword Succeeds    5s    100ms    The Lane Is    ${clip}

The Lane Is
    [Arguments]    ${clip}
    ${lane}=    Other Client Reads    INFO 1-20
    ${is}=    Evaluate    json.dumps((json.loads($lane)["foreground"] or {}).get("clip"))    json
    Should Be Equal    ${is}    ${clip}

*** Test Cases ***
Setup Offers The Scoreboard And Says What It Does
    [Tags]    DC-177    RP-210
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

A Period's End Starts The Intermission's Music And A Stop Does Not
    [Tags]    RP-210
    Other Client Sends    LOADBG 1-20 pause/organ-loop
    ${reply}=    Other Client Sends    AUTOMATION ADD period-end PARAMS {"to":"1-20","wait":0,"length":0}
    Should Start With    ${reply}    20
    The Scoreboard    1
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock runs
    The Scoreboard    0
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock stands
    Sleep    1500ms    a stop starts nothing
    The Lane Is    null
    The Scoreboard    1
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock runs
    Other Client Sends    MATCH SET CLOCK 19:58
    The Lane Should Be    "pause/organ-loop"

A Time Set By Hand Goes On From There
    [Tags]    DC-184    RP-210
    Go To    in-game
    Click    ovcp-score
    Should Be Visible    ovcp-clock-board
    Type Into    ovcp-clock-time    10:00
    Click    ovcp-clock-set
    Text Should Contain    ovcp-clock    10:0
    Take Screenshot    scoreboard-clock
    Click    ovcp-score
    Go To Setup    game

By Hand The Input Is Not Heard
    [Tags]    DC-177    RP-210
    Click    feed-gametime-off
    Should Not Be Visible    feed-gametime-state
    The Scoreboard    0
    Click    feed-gametime-gpio
    Text Should Be    feed-gametime-state    Scoreboard · the arena's clock stands
