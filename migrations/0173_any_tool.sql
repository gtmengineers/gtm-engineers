-- Any tool a company signs in to (Settings › Connections › All tools), beside the ones it adds by address: kept with the
-- added tools, so the same rules hold (which agents, reads run, changes ask first, every call logged).
alter table added_tools drop constraint if exists added_tools_transport_check;
alter table added_tools add constraint added_tools_transport_check check (transport in ('http', 'stdio', 'app'));
