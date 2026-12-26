*** Settings ***
Documentation     The mode for professional wrestling (#453): chosen in Sessions, it gives a show's shortcuts.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Mode Gives A Show's Shortcuts
    [Tags]    DC-157    RP-187
    Go To    sessions
    Text Should Be    gt-file-3    Professional wrestling
    Text Should Contain    gt-file-3-info    11 lanes · 11 shortcuts
    Click    gt-file-3-start
    Text Should Be    gametype-preview-name    Professional wrestling
    Take Screenshot    wrestling-preview
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Click    gametype-cancel
    Go To    in-game
    Text Should Be    ovcp-pad-name-1-20    Wrestler 1
    Text Should Be    ovcp-pad-name-1-70    Wrestler 6
    Text Should Be    ovcp-pad-name-2-10    Bell
    Text Should Be    ovcp-pad-name-2-20    Title fanfare
    Text Should Be    ovcp-pad-name-1-10    Intermission
    Take Screenshot    wrestling-ingame

An Entrance Cuts In And The Winner's Theme Is There Again
    [Tags]    RP-187
    OVCP Send    LOADBG 1-10 pause/organ-loop
    OVCP Send    LOADBG 1-20 sfx/make-some-noise LENGTH 1000
    OVCP Send    LOADBG 1-20 goals/rock-the-rink AUTO
    OVCP Send    LOADBG 1-70 pause/warmup-mix
    Go To    in-game
    Click    ovcp-pad-1-10
    Text Should Contain    ovcp-np-title    Organ Loop
    # the sting, and the theme after it by itself
    Click    ovcp-pad-1-20
    Text Should Contain    ovcp-np-title    Make Some Noise
    Text Should Contain    ovcp-np-title    Rock The Rink
    # the interruption
    Click    ovcp-pad-1-70
    Text Should Contain    ovcp-np-title    Warmup Mix
    Take Screenshot    wrestling-plays
    # the winner
    Click    ovcp-pad-1-20
    Text Should Contain    ovcp-np-title    Make Some Noise
    # it ends, and the intermission music stays away
    Click    ovcp-pad-1-20
    Text Should Be    ovcp-np-title    Nothing playing
    Sleep    1.5s
    Text Should Be    ovcp-np-title    Nothing playing
