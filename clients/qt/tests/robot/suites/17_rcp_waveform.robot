*** Settings ***
Documentation     Tracks with real files (#94): the server draws from the music folder (rinkdj-rcp --media, fake audio).
...               What the client sends: tst_rcpviews; what the server works out: `wave`.
Resource          ../resources/common.resource
Suite Setup       Start With A Music Folder
Suite Teardown    Stop RinkDJ

*** Keywords ***
Start With A Music Folder
    ${music}=    Make Music Folder
    Start RinkDJ    --media    ${music}

*** Test Cases ***
The Pads Show A File's Own Cover, Large
    [Tags]    DC-52
    RCP Send    LOADBG 1-60 test/quiet-then-loud
    RCP Send    LOADBG 1-50 test/quiet-then-loud
    RCP Send    LOADBG 1-20 test/quiet-then-loud
    RCP Log Should Contain    → THUMBNAIL RETRIEVE test/quiet-then-loud
    RCP Log Should Contain    (a picture,
    ${real}=    Get Property    rcp-pad-cover-1-50    real
    Should Be True    ${real}
    ${side}=    Get Property    rcp-pad-cover-1-50    side
    Should Be True    ${side} >= 120
    RCP Send    PLAY 1-20
    Take Screenshot    pad-covers
    RCP Send    STOP 1-20 MIX 0
    RCP Send    CLEAR 1-60 1
    RCP Send    CLEAR 1-50 1

Tracks Draws A File's Waveform
    [Tags]    DC-55
    RCP Send    LOADBG 1-60 test/quiet-then-loud SEEK 4000
    RCP Send    ENDPOINT 1-60 test/quiet-then-loud 15000
    Go To    tracks
    Click    tab-0
    Text Should Be    waveform    600 bars
    Text Should Be    start-value    Start 0:04.0
    Text Should Be    end-value    End 0:15.0
    Text Should Be    plays-value    Plays 0:11.0 of 0:20.0
    Click    track-line
    RCP Log Should Contain    → PLAY 1-60 test/quiet-then-loud SEEK
    Should Be Visible    playhead
    Take Screenshot    tracks-waveform
