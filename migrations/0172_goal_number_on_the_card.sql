-- A number given for a playbook refreshes the plan card in the chat too (chief.asks), not only the sidebar.
create or replace function pipeline.goal_number_changed() returns trigger language plpgsql as $$
begin
  perform pipeline.notify_views(new.company_id, array['chief.asks', 'chief.plans', 'chief.chat', 'chief.playbookList']);
  return null;
end $$;
