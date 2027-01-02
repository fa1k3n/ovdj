*** Settings ***
Documentation     The Engine does not answer (#1021): Desktop says so after 10 s, offers the one that it sees, and asks before it goes back from music.
Resource          ../resources/common.resource
Library           ../AwayEngine.py
Library           OperatingSystem
Suite Setup       Start OV DJ Desktop
Suite Teardown    Run Keywords    Nobody Is There Again    AND    Remove Environment Variable    OVDJ_ENGINES    AND    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
It Says That Nobody Answers And Offers The One It Sees
    [Tags]    DC-201
    Stop Client
    ${there}=    OVCP Address
    Set Environment Variable    OVDJ_ENGINES    ${there} 127.0.0.1:1
    # an address kept for examples: nobody has it, and nobody says so
    Start Client    --ovcp    192.0.2.1
    Text Should Contain    ovcp-offline    Connecting to
    Should Not Be Visible    ovcp-away-head
    Should Be Visible    ovcp-away-head    timeout=15s
    Text Should Be    ovcp-away-head    OV DJ Engine at 192.0.2.1 does not answer.
    Text Should Be    ovcp-away-check    Is its computer on, and is this one on the same network? It is tried all the time.
    Text Should Be    ovcp-away-use-0    Use the one on this computer, ${there}    timeout=10s
    Should Not Be Visible    ovcp-away-use-1
    Take Screenshot    away-in-game
    Go To Setup    server
    Text Should Be    away-head    OV DJ Engine at 192.0.2.1 does not answer.
    Text Should Be    server-status    192.0.2.1:5270 does not answer. It is tried all the time.
    Take Screenshot    away-setup
    Go To Setup    look
    Choose Language    sv
    Go To Setup    server
    Text Should Be    away-head    OV DJ Engine på 192.0.2.1 svarar inte.
    Take Screenshot    away-setup-sv
    Go To Setup    look
    Choose Language    en
    Click    skin-light
    Go To    in-game
    Should Be Visible    ovcp-away-use-0    timeout=10s
    Take Screenshot    away-light
    Go To Setup    look
    Click    skin-dark

One Press Uses It For Now
    [Tags]    DC-201
    ${there}=    OVCP Address
    Go To Setup    server
    Click    away-use-0
    Client Should Be Connected    timeout=10s
    Text Should Be    server-status    Connected to ${there}
    Text Should Contain    server-home    The address kept is 192.0.2.1
    Should Not Be Visible    offline-banner
    Take Screenshot    away-for-now

It Does Not Go Back In The Middle Of An Announcement, Nor Over An Address Half Written
    [Tags]    DC-201
    Stop Client
    ${home}=    An Address Where Nobody Is
    Start Client    --ovcp    ${home}
    Should Be Visible    ovcp-away-use-0    timeout=20s
    Click    ovcp-away-use-0
    Client Should Be Connected    timeout=10s
    Click    ovcp-announce
    OVCP Log Should Contain    → MIXER
    It Answers Again
    Text Should Be    ovcp-away-use-0    Go back to it    timeout=12s
    Go To Setup    server
    Type Into    server-url    arena
    ${typed}=    Get Property    server-url    text
    Click    away-use-0
    Text Should Contain    server-status    ${home}
    Item Property Should Be    server-url    text    ${typed}
    Nobody Is There Again

Once Music Was Heard It Asks Before It Goes Back
    [Tags]    DC-201
    Stop Client
    ${home}=    An Address Where Nobody Is
    Start Client    --ovcp    ${home}
    Should Be Visible    ovcp-away-use-0    timeout=20s
    Click    ovcp-away-use-0
    Client Should Be Connected    timeout=10s
    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Click    ovcp-pad-1-60
    Should Be Visible    now-bar
    It Answers Again
    Text Should Be    ovcp-away-head    OV DJ Engine at ${home} answers again.    timeout=12s
    Should Be Visible    now-bar
    Text Should Be    ovcp-away-use-0    Go back to it
    Take Screenshot    away-again
    # Space is the music's in In-game, also when the button has the keys
    Press Key    Space    item=ovcp-away-use-0
    Text Should Be    ovcp-away-use-0    Go back to it
    Client Should Be Connected
    Click    ovcp-away-use-1
    Should Not Be Visible    ovcp-away-head
    Client Should Be Connected
    ${there}=    OVCP Address
    Client Setting Should Be    ovcp    ${there}
