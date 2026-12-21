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
