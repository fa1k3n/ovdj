*** Settings ***
Documentation     A Contour ShuttlePRO v2 (#384) in the desktop app, against a real ovdj-engine with headphones: the wheel and the ring
...               go through a song, heard in the headphones and never in the arena, and the buttons do what they were taught.
...               It is one in memory (OVDJ_SHUTTLE_DEVICE=fake) that says the reports a real one sends.
Resource          ../resources/common.resource
Suite Setup       Start With Headphones
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Headphones
    Give The Venue Headphones
    Start OV DJ Desktop
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    OVCP Send    LOADBG 1-60 pause/organ-loop

The Line Is Between
    [Arguments]    ${least}    ${most}    ${item}=view-tracks    ${property}=at
    ${at}=    Get Property    ${item}    ${property}
    Should Be True    ${least} <= float(${at}) <= ${most}    The line is at ${at}, not between ${least} and ${most}

*** Test Cases ***
It Is Off Until It Is Turned On
    [Tags]    DC-134
    Go To Setup    shuttle
    Text Should Be    shuttle-status    Off
    Should Not Be Visible    setup-wrong-shuttle
    Click    toggle-shuttle
    Text Should Be    shuttle-status    The ShuttlePRO is connected
    Shuttle Is Plugged    false
    Text Should Contain    shuttle-status    No ShuttlePRO found
    Should Be Visible    setup-wrong-shuttle
    Shuttle Is Plugged    true
    Text Should Be    shuttle-status    The ShuttlePRO is connected
    Should Not Be Visible    setup-wrong-shuttle
    Shuttle Says    0000000000    0001000000
    Text Should Be    shuttle-last    Wheel: forwards
    Shuttle Button    15
    Text Should Be    shuttle-last    Button 15
    Take Screenshot    shuttle-setup

A Button Is Learned, And Esc Leaves It As It Was
    [Tags]    DC-136
    Text Should Be    shuttle-play-button    Button 12
    Click    shuttle-play-set
    Text Should Be    shuttle-play-button    Press a button…
    Press Key    Escape
    Text Should Be    shuttle-play-button    Button 12
    Click    shuttle-play-set
    Shuttle Button    13
    Text Should Be    shuttle-play-button    Button 13
    Text Should Be    shuttle-stop-button    Not set
    Click    shuttle-reset
    Text Should Be    shuttle-play-button    Button 12
    Text Should Be    shuttle-stop-button    Button 13

The Wheel Steps Through The Song In Media, In The Headphones
    [Tags]    DC-135
    Go To    tracks
    Type Into    media-search    rock
    Click    media-song-0
    # ten steps, a second
    Shuttle Says    0000000000    0001000000    0002000000    0003000000    0004000000    0005000000    0006000000    0007000000    0008000000    0009000000    000a000000
    OVCP Log Should Contain    → PLAY PFL goals/rock-the-rink SEEK 1000 LENGTH 140
    The Line Is Between    0.99    1.01
    # it does not say that the song plays
    Text Should Be    media-play    Play
    Take Screenshot    shuttle-media
    # back past the start
    Shuttle Says    00e0000000
    Sleep    300ms
    The Line Is Between    0    0.01
    OVCP Log Should Not Contain    → PLAY 1-

The Ring Winds The Song And Stops Where It Is Let Go
    [Tags]    DC-135
    # not over the list, where it scrolls
    Click    media-wave
    ${from}=    Get Property    view-tracks    at
    Shuttle Says    05e0000000
    Sleep    1s
    Shuttle Says    00e0000000
    ${at}=    Get Property    view-tracks    at
    Should Be True    ${from} + 3 < ${at} < ${from} + 7
    Sleep    400ms
    The Line Is Between    ${at}    ${at}
    # at its own speed it plays on, and is silent when the ring is let go
    Shuttle Says    03e0000000
    OVCP Log Should Contain    LENGTH 86400000
    Shuttle Says    00e0000000
    OVCP Log Should Contain    → STOP PFL
    OVCP Log Should Not Contain    → PLAY 1-

The Buttons Work On The Song In Media
    [Tags]    DC-136
    Shuttle Says    0000000000    0014000000
    Sleep    300ms
    Shuttle Button    10
    OVCP Log Should Contain    → POINTS goals/rock-the-rink
    Shuttle Button    12
    Text Should Be    media-play    Pause
    Shuttle Button    12
    Text Should Be    media-play    Play

It Goes Through The Lane In The Timeline
    [Tags]    DC-135
    Go To    planning
    Click    plan-view-timeline
    Click    tl-1-60-title
    Shuttle Says    0000000000    0014000000
    OVCP Log Should Contain    LENGTH 140 LANE 1-60
    Take Screenshot    shuttle-timeline
    Shuttle Button    15
    Shuttle Says    0014000000    0019000000
    OVCP Log Should Contain    → PLAY PFL pause/organ-loop SEEK 500 LENGTH 140 LANE 1-60

On A Lane That Plays The Wheel Moves The Music Once, When It Rests
    [Tags]    DC-135
    OVCP Send    PLAY 1-60
    Sleep    500ms
    Shuttle Says    0000000000    0001000000    0002000000    0003000000
    OVCP Log Should Not Contain    → CALL 1-60 SEEK
    Sleep    100ms
    Shuttle Says    0004000000    0005000000
    Take Screenshot    shuttle-live
    OVCP Log Should Contain    → CALL 1-60 SEEK
    Sleep    500ms
    ${seeks}=    OVCP Log Count    → CALL 1-60 SEEK
    Should Be Equal As Integers    ${seeks}    1
    # the ring is heard in the headphones, and the arena plays on
    Shuttle Says    0605000000
    Sleep    500ms
    Shuttle Says    0005000000
    ${seeks}=    OVCP Log Count    → CALL 1-60 SEEK
    Should Be Equal As Integers    ${seeks}    1
    OVCP Log Should Not Contain    → STOP 1-60
    # Stop music
    Shuttle Button    13
    OVCP Log Should Contain    → STOP
