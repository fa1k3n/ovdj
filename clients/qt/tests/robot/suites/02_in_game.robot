*** Settings ***
Documentation     The In-game view: pads, Now playing, the scoreboard and the keys.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
There Is A Pad For Every Slot
    [Tags]    DC-03
    FOR    ${slot}    IN    home    away    pause    pen    pp    to    int    warm    fade
        Should Be Visible    pad-${slot}
    END
    Text Should Be    pad-home-name    Home goal
    Text Should Be    pad-home-next    Next: Top Shelf
    Text Should Be    pad-home-count    2 / 3 played
    Text Should Be    pad-warm-next    All played · press to start over

A Home Goal Plays Its Song, Counts The Goal And Then Comes Back
    [Tags]    DC-03    DC-04
    Click    pad-home
    Text Should Be    np-title    Top Shelf
    Text Should Be    sb-home-score    3
    Engine State Should Be    score.home    3
    Text Should Contain    np-resume    Blue Line Blues
    # a track counts as played once it has played
    Text Should Be    pad-home-count    2 / 3 played
    Text Should Be    pad-home-next    Last one
    Take Screenshot    goal

Pause Stops And Starts What Plays
    [Tags]    DC-04
    Click    btn-pause
    Text Should Be    btn-pause    Play
    Engine State Should Be    now.paused    true
    Click    btn-pause
    Text Should Be    btn-pause    Pause
    Engine State Should Be    now.paused    false

Next Goes On To The Queue
    [Tags]    DC-04
    Controller Sends    {"cmd":"panic"}
    Controller Sends    {"cmd":"play_slot","slot":"pen"}
    Text Should Be    np-title    Sin Bin Shuffle
    Click    btn-next
    Text Should Be    np-title    Mezzanine Lights
    Text Should Contain    np-artist    Queue

Fade Out Stops The Music
    [Tags]    DC-03    DC-04
    Controller Sends    {"cmd":"auto","on":false}
    Click    pad-fade
    Text Should Contain    np-artist    fading
    Text Should Be    np-title    Silence    timeout=6s
    Should Be Disabled    btn-fade

The Scoreboard Counts, Takes Back And Runs The Clock
    [Tags]    DC-05
    ${before}=    Get Text    sb-away-score
    Click    sb-away-score
    ${plus}=    Evaluate    int(${before}) + 1
    Text Should Be    sb-away-score    ${plus}
    Right Click    sb-away-score
    Text Should Be    sb-away-score    ${before}
    Click    sb-clock
    Engine State Should Be    clockRun    true
    Text Should Not Contain    sb-clock    12:47    timeout=3s
    Click    sb-clock
    Engine State Should Be    clockRun    false
    Click    sb-period
    Text Should Be    sb-period    Period 3

The Keys Play, Pause And Fade
    [Tags]    DC-06
    Press Key    F4
    Text Should Contain    np-title    ${EMPTY}
    Engine State Should Be    now.id    pen
    Press Key    Space
    Engine State Should Be    now.paused    true
    Press Key    Space
    Engine State Should Be    now.paused    false
    Press Key    Escape
    Engine State Should Be    now    None    timeout=6s

The Keys Do Nothing While Typing
    [Tags]    DC-06
    Go To    sessions
    Type Into    team-home-name    Norrby
    Press Key    F1
    Press Key    Space
    Sleep    0.5s
    Engine State Should Be    now    None
    Go To    in-game

Auto-Advance Can Be Switched
    [Tags]    DC-03
    Click    toggle-auto
    Engine State Should Be    auto    true
    Click    toggle-auto
    Engine State Should Be    auto    false

Pads Show Their Keys And The Team
    [Tags]    DC-03
    Text Should Be    pad-pause-keys    F3 · K3
    Text Should Contain    pad-home-keys    F1 · K1
    ${team}=    Engine State    teams.home.name
    Text Should Contain    pad-home-keys    ${team}
