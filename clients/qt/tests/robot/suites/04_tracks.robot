*** Settings ***
Documentation     The Tracks view: start points and preview.
Resource          ../resources/common.resource
Suite Setup       Run Keywords    Start RinkDJ    AND    Go To    tracks
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
A Track's Start Moves By Half A Second
    [Tags]    DC-08
    Click    tab-home
    Click    track-1
    Text Should Be    edit-title    Light the Lamp
    Text Should Be    start-value    0:06.0
    Click    btn-nudge-fwd
    Text Should Be    start-value    0:06.5
    Engine State Should Be    slots.0.tracks.1.start    6.5
    Click    btn-nudge-back
    Click    btn-nudge-back
    Text Should Be    start-value    0:05.5
    Text Should Be    track-1-start    0:05.5

A Track Can Be Previewed From Its Start
    [Tags]    DC-08
    Click    tab-pen
    Click    track-2
    Text Should Be    edit-title    Hooking Blues
    Click    btn-preview
    Engine State Should Be    now.preview    true
    Engine State Should Be    now.id    pen
    Engine State Should Be    now.i    2
    Engine State Should Be    slots.3.tracks.2.st    w
    Take Screenshot    preview

The Start Can Be Set To Where It Plays
    [Tags]    DC-08
    Engine Message Should Reach    tick    pos    41
    Click    btn-setstart
    ${start}=    Engine State    slots.3.tracks.2.start
    Should Be True    ${start} > 40.5
