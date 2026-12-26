*** Settings ***
Documentation     The mixer's level meters (#322), on a server that mixes for real and sends the music over the network, where the
...               clock takes the place of an output: nothing is heard.
Resource          ../resources/common.resource
Suite Setup       Start With The Music On Desks
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With The Music On Desks
    ${folder}=    Make Music Folder
    Give The Venue Its Music On Desks
    Start OV DJ Desktop    --sound    --media    ${folder}
    Go To Setup    sound
    Click    toggle-listen
    Text Should Be    listen-state    Connected
    OVCP Send    LOADBG 1-60 test/quiet-then-loud SEEK 10000
    OVCP Send    LOADBG 1-60 test/quiet-then-loud SEEK 10000

The Peak Is Above
    [Arguments]    ${meter}    ${db}
    ${peak}=    Get Property    mixer-${meter}-meter    peak
    Should Be True    ${peak} > ${db}

The Meter Stands Still
    [Arguments]    ${meter}
    ${peak}=    Get Property    mixer-${meter}-meter    peak
    Should Be True    ${peak} <= -48

*** Test Cases ***
The Meters Move With What The Bus Plays
    [Tags]    DC-125
    Go To    mixer
    The Meter Stands Still    1
    OVCP Send    PLAY 1-60
    Wait Until Keyword Succeeds    4s    0.1s    The Peak Is Above    1    -40
    Wait Until Keyword Succeeds    2s    0.1s    The Peak Is Above    master    -40
    The Meter Stands Still    2
    Take Screenshot    mixer-meters
    # muted: silent, and the song plays on
    Click    mixer-1-mute
    Wait Until Keyword Succeeds    3s    0.1s    The Meter Stands Still    1
    Wait Until Keyword Succeeds    3s    0.1s    The Meter Stands Still    master
    Click    mixer-1-mute
    Wait Until Keyword Succeeds    3s    0.1s    The Peak Is Above    1    -40
    # the master is after the bus: down, nothing comes out of it
    OVCP Send    MIXER MASTER VOLUME 0
    Wait Until Keyword Succeeds    3s    0.1s    The Meter Stands Still    1
    OVCP Send    MIXER MASTER VOLUME 1
    Wait Until Keyword Succeeds    3s    0.1s    The Peak Is Above    1    -40

The Meters Fall When The Server Is Gone And Stay Down When It Is Back
    [Documentation]    #443: they kept the last level, also after a restart with nothing playing.
    [Tags]    DC-125
    Go To    mixer
    OVCP Send    PLAY 1-60
    Wait Until Keyword Succeeds    4s    0.1s    The Peak Is Above    1    -40
    Stop OVCP Server
    Wait Until Keyword Succeeds    1s    0.05s    The Meter Stands Still    1
    Wait Until Keyword Succeeds    1s    0.05s    The Meter Stands Still    master
    # another server, on which nothing plays
    Start OVCP Server
    OVCP Should Be Connected
    The Meter Stands Still    1
    The Meter Stands Still    2
    The Meter Stands Still    master
    Go To    in-game
    Text Should Be    ovcp-meter    –
