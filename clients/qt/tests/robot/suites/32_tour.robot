*** Settings ***
Documentation     The first-time tour (#295): seven steps over the real app, shown once, after which everything is set up for
...               basic use. Its client is started with --tour, as tests otherwise start without it.
Resource          ../resources/common.resource
Test Teardown     Run Keywords    Screenshot If Failed    AND    Stop Everything

*** Keywords ***
Start With The Tour
    [Arguments]    @{more}
    Start Client    --tour    --ovcp-terminal    @{more}
    OVCP Should Be Connected
    Resize Window    1366    768

Step Should Be
    [Arguments]    ${number}    ${title}
    Text Should Be    tour-step    ${number} of 7    timeout=6s
    Text Should Be    tour-title    ${title}
    Sleep    0.5s    # the page has come, and the part is found
    Take Screenshot    tour-${number}

Sent Exactly Once
    [Arguments]    ${command}
    OVCP Log Should Contain    ${command}
    ${log}=    OVCP Log
    Should Contain X Times    ${log}    ${command}    1

*** Test Cases ***
The Tour Sets Everything Up And Is Not Shown Again
    [Tags]    DC-120    DC-119
    Start OVCP Server Without Lanes
    Start With The Tour
    Step Should Be    1    Welcome to ${PRODUCT}
    Click    tour-next
    Step Should Be    2    The shortcuts
    # the dimmed app takes no presses, and the keys play nothing
    Press Key    F1    item=tour
    OVCP Log Should Not Contain    → PLAY
    Click    tour-next
    OVCP Log Should Contain    → GAMETYPE LOAD
    Text Should Be    tour-next    Next
    Click    tour-back
    Text Should Be    tour-step    1 of 7
    Click    tour-next
    Click    tour-next
    Step Should Be    3    Put songs in them
    # what the user does in it is real: a song put in Home goal is theirs, and the tour leaves that lane alone
    Click    media-lane-1-60
    Click    media-song-3
    Press Key    E
    OVCP Log Should Contain    → LOADBG 1-60
    Text Should Not Contain    tour-text    Home goal
    Click    tour-next
    Step Should Be    4    During the game
    OVCP Log Should Contain    → LOADBG 1-10
    OVCP Log Should Contain    → LOADBG 1-20
    OVCP Log Should Contain    → LOADBG 1-40
    OVCP Log Should Contain    → LOADBG 1-50
    Sent Exactly Once    → LOADBG 1-60
    Click    tour-next
    Step Should Be    5    The set list
    Text Should Contain    tour-text    demo clips
    Click    tour-next
    Step Should Be    6    Save the game
    Type Into    tour-name    Norrby U16
    Press Key    Return    item=tour-name
    Sent Exactly Once    → SESSION SAVE "Norrby U16"
    Step Should Be    7    Ready to use
    Client Setting Should Be    tourSeen    false
    Click    tour-next
    Should Not Be Visible    tour
    Client Setting Should Be    tourSeen    true
    Text Should Contain    footer-session    Norrby U16
    # the second time it does not come
    Stop Client
    Start With The Tour
    Should Be Visible    ovcp-ingame
    Sleep    4s
    Should Not Be Visible    tour
    # until it is asked for
    Go To Setup    look
    Click    btn-tour
    Text Should Be    tour-step    1 of 7

It Sets Up The Same In Swedish
    [Documentation]    What it does must not hang on the English words (#259).
    [Tags]    DC-119    DC-110
    Start OVCP Server Without Lanes
    Start Client
    Go To Setup    look
    Click    language-sv
    Client Setting Should Be    language    sv
    Stop Client
    Start With The Tour
    Text Should Be    tour-step    1 av 7    timeout=6s
    Click    tour-next
    Text Should Be    tour-title    Genvägarna
    Take Screenshot    tour-sv
    Click    tour-next
    OVCP Log Should Contain    → GAMETYPE LOAD
    Text Should Be    toast    Standard är laddad
    Text Should Be    tour-next    Nästa
    Click    tour-next
    Text Should Be    tour-title    Lägg låtar på dem
    Take Screenshot    tour-sv-songs
    Click    tour-next
    OVCP Log Should Contain    → LOADBG 1-60
    Click    tour-next
    Take Screenshot    tour-sv-setlist

Skip Keeps What Is Done And Says How To Finish
    [Tags]    DC-120
    Start OVCP Server Without Lanes
    Start With The Tour
    Text Should Be    tour-step    1 of 7    timeout=6s
    Click    tour-next
    Click    tour-next
    Text Should Be    tour-next    Next
    Click    tour-skip
    Text Should Contain    tour-text    Left to do: put songs in
    Text Should Contain    tour-text    Show the tour again
    Take Screenshot    tour-skipped
    Client Setting Should Be    tourSeen    true
    Click    tour-next
    Should Not Be Visible    tour
    Should Be Visible    ovcp-pad-1-60

Without A Server It Shows Where To Connect
    [Tags]    DC-120
    Start OVCP Server Without Lanes
    Stop OVCP Server
    Start Client    --tour
    Resize Window    1366    768
    Text Should Be    tour-step    1 of 7    timeout=8s
    Text Should Contain    tour-text    not connected yet
    Should Be Visible    setup-server
    Should Be Disabled    tour-next
    Sleep    0.5s
    Take Screenshot    tour-no-server
    # it goes on by itself once the server is there
    Start OVCP Server Without Lanes
    Text Should Contain    tour-text    They are connected    timeout=15s
    Click    tour-next
    Text Should Be    tour-step    2 of 7

With An Empty Music Folder It Says What Is Left
    [Tags]    DC-119
    ${folder}=    Evaluate    tempfile.mkdtemp(prefix="ovdj-desktop-robot-")    modules=tempfile
    Start OVCP Server Without Lanes    --media    ${folder}
    Start With The Tour
    Text Should Be    tour-step    1 of 7    timeout=6s
    Click    tour-next
    Click    tour-next
    Text Should Be    tour-next    Next
    Click    tour-next
    Text Should Contain    tour-text    no songs in the music folder
    Text Should Be    tour-next    Next
    Click    tour-next
    Click    tour-next
    Text Should Contain    tour-text    still empty: Home goal
    Click    tour-next
    Click    tour-next
    Text Should Be    tour-title    Almost ready
    Text Should Contain    tour-text    Left to do: put songs in Home goal

It Is Never There While A Lane Plays
    [Tags]    DC-120
    Start OVCP Server
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    OVCP Send    LOADBG 1-20 pause/warmup-mix
    OVCP Send    PLAY 1-20
    Stop Client
    # it does not start
    Start With The Tour
    Sleep    4s
    Should Not Be Visible    tour
    Client Setting Should Be    tourSeen    false
    Go To Setup    look
    Should Be Disabled    btn-tour
    OVCP Send    STOP 1-20
    # and stops when one begins
    Sleep    0.5s
    Click    btn-tour
    Should Be Visible    tour
    OVCP Send    PLAY 1-20
    Should Not Be Visible    tour
    Client Setting Should Be    tourSeen    false
