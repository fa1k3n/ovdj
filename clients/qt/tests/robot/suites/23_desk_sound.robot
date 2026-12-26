*** Settings ***
Documentation     The headphones on this computer (#90): a server that mixes them for real and sends them over the network. No output
...               is used on either side: the arena's is one that no computer has, and here the clock takes the place of one.
Resource          ../resources/common.resource
Suite Setup       Start With Headphones On Desks
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Headphones On Desks
    ${folder}=    Make Music Folder
    Set Suite Variable    ${music}    ${folder}
    Give The Venue Headphones On Desks
    Start OV DJ Desktop    --sound    --media    ${music}
    OVCP Send    LOADBG 1-60 test/quiet-then-loud SEEK 10000

Sound Comes
    ${level}=    Get Property    listen-level    level
    Should Be True    ${level} > 0.2

Silence Comes
    ${level}=    Get Property    listen-level    level
    Should Be True    ${level} < 0.01

Listening Begins
    Click    headphones-listen
    ${on}=    Get Property    headphones-listen    on
    Should Be True    ${on}

*** Test Cases ***
The Headphones Are Heard On This Computer
    [Tags]    DC-94
    # nobody hears them yet: said, and nothing is played
    Text Should Be    ovcp-pad-song-1-60    Quiet Then Loud
    Click    headphones-listen
    Should Not Be Visible    listening-tint
    Go To    planning
    Text Should Be    plan-1-60-pfl    dead
    ${says}=    Get Property    plan-1-60-pfl    says
    Should Contain    ${says}    nobody hears the headphones
    Go To Setup    sound
    Text Should Contain    headphones-status    Nobody hears them yet
    Click    toggle-listen
    Text Should Be    listen-state    Connected
    Text Should Be    headphones-status    Ready
    Should Be Visible    listen-output-0
    Text Should Contain    listen-output-1    test
    Silence Comes
    Take Screenshot    listen-setup
    # what is listened to comes here
    Go To    in-game
    Click    headphones-listen
    Click    ovcp-pad-1-60
    Text Should Contain    headphones-now    Quiet
    Click    headphones-listen
    Go To Setup    sound
    Wait Until Keyword Succeeds    3s    0.1s    Sound Comes
    Take Screenshot    listen-hears
    Click    headphones-now
    Wait Until Keyword Succeeds    2s    0.1s    Silence Comes

A Desk That Goes Away Ends What Only It Heard
    [Tags]    DC-94    RP-128
    Go To    in-game
    Click    headphones-listen
    Click    ovcp-pad-1-60
    Text Should Contain    headphones-now    Quiet
    Click    headphones-listen
    Go To Setup    sound
    Click    toggle-listen
    Text Should Contain    toast    Listening ended
    Should Not Be Visible    headphones-now
    Should Not Be Visible    listen-state
    # remembered, also over a restart of the server
    Click    toggle-listen
    Text Should Be    listen-state    Connected
    Stop OVCP Server
    Start OVCP Server    --sound    --media    ${music}
    Text Should Be    listen-state    Connected    timeout=10s

What Is Heard Goes On While The Pages Are Built
    [Tags]    DC-94    DC-153
    # each page is built before its first visit, in the first seconds: that is not to leave it, which ends what was heard on it
    Stop Client
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    # refused until this computer hears them
    Wait Until Keyword Succeeds    10s    0.1s    Listening Begins
    Click    ovcp-pad-1-60
    Text Should Contain    headphones-now    Quiet
    Sleep    5s
    Text Should Contain    headphones-now    Quiet
    ${times}=    OVCP Log Count    CLEAR PFL
    Should Be Equal As Integers    ${times}    1    msg=the song was stopped by itself
