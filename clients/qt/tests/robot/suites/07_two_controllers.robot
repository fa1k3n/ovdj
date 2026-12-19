*** Settings ***
Documentation     Changes on another controller (a phone, the web client, a Stream Deck) show in the desktop client, and the other way round.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
A Goal From The Phone Shows Within A Second
    [Tags]    DC-14
    Controller Sends    {"cmd":"play_slot","slot":"away"}
    Text Should Be    sb-away-score    2    timeout=1s
    Text Should Be    np-title    Quiet Clap    timeout=1s

New Team Names Show Within A Second
    [Tags]    DC-14    SE-12
    Controller Sends    {"cmd":"teams","home":{"name":"Lynx","short":"LYX"},"away":{"name":"Ravens","short":"RAV"}}
    Text Should Be    sb-home-short    LYX    timeout=1s
    Text Should Be    sb-away-short    RAV    timeout=1s

What The Desktop Does Reaches The Other Controllers
    [Tags]    DC-14
    Click    sb-home-score
    Engine State Should Be    score.home    3    timeout=1s
    Click    pad-pp
    Engine State Should Be    now.id    pp    timeout=1s
