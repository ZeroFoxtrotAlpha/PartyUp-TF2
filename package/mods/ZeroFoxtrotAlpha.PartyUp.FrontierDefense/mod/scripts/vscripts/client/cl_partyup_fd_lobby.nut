// PartyUp's Frontier Defense: tells the private match lobby's menu how many players are in it.

global function PartyUp_FrontierDefenseLobbyInit

void function PartyUp_FrontierDefenseLobbyInit()
{
	if ( IsLobby() )
		thread CountPlayers()
}

void function CountPlayers()
{
	int last = -1
	while ( true )
	{
		wait 0.5
		int players = GetPlayerArray().len()
		if ( players == last )
			continue
		last = players
		RunUIScript( "PartyUp_FrontierDefensePlayers", players )
	}
}