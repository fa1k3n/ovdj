*** Settings ***
Documentation     Media with real files (#94, #122): the server draws from the music folder (ovdj-engine --media, fake audio).
...               What the client sends: tst_ovcpviews; what the server works out: `wave`.
Resource          ../resources/common.resource
Suite Setup       Start With A Music Folder
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Music Folder
    ${music}=    Make Music Folder
    Start OV DJ Desktop    --media    ${music}

The Waveform Is Drawn
    ${bars}=    Get Property    waveform    loud
    Should Be True    ${bars} > 100

The Waveform Is Lower Than
    [Arguments]    ${ink}
    ${now}=    Get Property    waveform    ink
    Should Be True    ${now} < ${ink}

The Song's Sound Is In The Timeline
    ${bars}=    Get Property    tl-1-50-song-1-wave    loud
    Should Be True    ${bars} > 50

The Pad Has The File's Cover
    [Documentation]    The picture is drawn a moment after it came.
    ${real}=    Get Property    ovcp-pad-cover-1-50    real
    Should Be True    ${real}

*** Test Cases ***
The Pads Show A File's Own Cover, Large
    [Tags]    DC-52
    OVCP Send    LOADBG 1-60 test/quiet-then-loud
    OVCP Send    LOADBG 1-50 test/quiet-then-loud
    OVCP Send    LOADBG 1-20 test/quiet-then-loud
    OVCP Log Should Contain    → THUMBNAIL RETRIEVE test/quiet-then-loud
    OVCP Log Should Contain    (a picture,
    Wait Until Keyword Succeeds    3s    0.1s    The Pad Has The File's Cover
    ${side}=    Get Property    ovcp-pad-cover-1-50    side
    Should Be True    ${side} >= 120
    OVCP Send    PLAY 1-20
    Take Screenshot    pad-covers
    OVCP Send    STOP 1-20 MIX 0
    OVCP Send    CLEAR 1-60 1
    OVCP Send    CLEAR 1-50 1

The Timeline Draws A Song's Sound And Says Its Name
    [Documentation]    A mark with the id `from` hid what the wave and the name's place read by that word.
    [Tags]    DC-62
    OVCP Send    LOADBG 1-50 test/quiet-then-loud REPLACE
    Go To    planning
    Click    plan-view-timeline
    Should Be Visible    tl-1-50-song-1-name
    Wait Until Keyword Succeeds    5s    0.1s    The Song's Sound Is In The Timeline
    Take Screenshot    timeline-waveform
    OVCP Send    CLEAR 1-50 1
    Click    plan-view-covers

Media Draws A File's Waveform
    [Tags]    DC-55    DC-76
    OVCP Send    POINTS test/quiet-then-loud IN 4000 OUT 15000
    Go To    tracks
    Type Into    media-search    quiet then loud
    Click    media-song-0
    Wait Until Keyword Succeeds    3s    0.1s    The Waveform Is Drawn
    Text Should Be    start-value    In 0:04.0
    Text Should Be    end-value    Out 0:15.0
    Item Property Should Be    media-length    text    11.0 s
    Click    media-play
    OVCP Log Should Contain    test/quiet-then-loud SEEK 4000 PREVIEW
    Should Be Visible    playhead
    Take Screenshot    tracks-waveform

The Waveform Follows The Points Of The Level
    [Tags]    DC-107
    Go To    tracks
    Type Into    media-search    quiet then loud
    Click    media-song-0
    Wait Until Keyword Succeeds    3s    0.1s    The Waveform Is Drawn
    ${ink}=    Get Property    waveform    ink
    OVCP Send    LEVELS test/quiet-then-loud 9000 0 11000 -12 14000 -12 16000 0
    Text Should Contain    level-point-2    −12.0 dB
    Wait Until Keyword Succeeds    3s    0.1s    The Waveform Is Lower Than    ${ink} * 0.95
    Take Screenshot    level-points-sound
    OVCP Send    LEVELS test/quiet-then-loud NONE
    Should Not Be Visible    level-point-0
