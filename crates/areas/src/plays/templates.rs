//! Play library ported from Node's `pipeline/plays/templates.ts`.
use serde_json::{Value, json};
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
pub struct Template {
    pub key: String,
    pub name: String,
    pub job: String,
    pub description: String,
    pub trigger: Value,
    pub entity: String,
    pub needs: Option<String>,
    pub hidden: bool,
    pub questions: Vec<Value>,
}
static ALL: LazyLock<Vec<Template>> = LazyLock::new(|| {
    serde_json::from_str(r###"[
  {
    "key": "tam",
    "name": "Find ICP accounts and contacts",
    "job": "Find accounts",
    "description": "Search for companies that fit, check each one, research what they sell, find the right person and their email, write a first line.",
    "trigger": {
      "type": "manual"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "industry",
        "question": "What kind of companies?",
        "options": [
          "B2B SaaS",
          "Fintech",
          "Professional services",
          "Healthcare tech"
        ],
        "why": "It's what the search and the fit check look for.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "countries",
        "question": "Which countries?",
        "options": [
          "United States",
          "US and Canada",
          "UK and EU",
          "Anywhere"
        ],
        "why": "Data and good send times differ by region."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "researched",
    "name": "Researched list",
    "job": "Find accounts",
    "description": "Find companies that fit, write a research report on each one that passes, find the right person and their email, then a first line from the report.",
    "trigger": {
      "type": "manual"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "industry",
        "question": "What kind of companies?",
        "options": [
          "B2B SaaS",
          "Fintech",
          "Professional services",
          "Healthcare tech"
        ],
        "why": "It's what the search and the fit check look for.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "countries",
        "question": "Which countries?",
        "options": [
          "United States",
          "US and Canada",
          "UK and EU",
          "Anywhere"
        ],
        "why": "Data and good send times differ by region."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "websites",
    "name": "Decision makers from a list of websites",
    "job": "Find contacts",
    "description": "Upload websites; we find the right person at each and their verified email.",
    "trigger": {
      "type": "csv"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "lookalikes",
    "name": "Lookalikes of your best customers",
    "job": "Find accounts",
    "description": "Name a few of your best customers; we find companies like them, check fit and find contacts.",
    "trigger": {
      "type": "manual"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "seeds",
        "question": "Name 2 or 3 of your best customers (websites).",
        "options": [
          "Use my customers in Audiences"
        ],
        "why": "We look for companies like these.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "countries",
        "question": "Which countries?",
        "options": [
          "United States",
          "US and Canada",
          "UK and EU",
          "Anywhere"
        ],
        "why": "Data and good send times differ by region."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "hiring",
    "name": "Hiring-signal outbound",
    "job": "Signals",
    "description": "Every week, find companies hiring for roles that mean they need you, and reach the right person with a line about the role.",
    "trigger": {
      "type": "schedule",
      "every": "weekly"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "industry",
        "question": "What kind of companies?",
        "options": [
          "B2B SaaS",
          "Fintech",
          "Professional services",
          "Healthcare tech"
        ],
        "why": "It's what the search and the fit check look for.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "countries",
        "question": "Which countries?",
        "options": [
          "United States",
          "US and Canada",
          "UK and EU",
          "Anywhere"
        ],
        "why": "Data and good send times differ by region."
      },
      {
        "field": "roles",
        "question": "Which job posts show they need you?",
        "options": [
          "Growth or performance marketing",
          "Paid social",
          "Sales or SDR",
          "Engineering"
        ],
        "multi": true,
        "why": "A company hiring for this has the problem you solve."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "funding_news",
    "name": "Funding and news outbound",
    "job": "Signals",
    "description": "Watch your accounts for new funding or news, reach out while it's fresh.",
    "trigger": {
      "type": "segment",
      "every": "weekly"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "segment",
        "question": "Which accounts should we watch?",
        "options": [
          "Target accounts",
          "All companies in Audiences"
        ],
        "why": "The play runs over this list on its schedule."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "champions",
    "name": "Champion job changes",
    "job": "Signals",
    "description": "When a customer contact moves to a new company, find their new email and reach them there.",
    "trigger": {
      "type": "segment",
      "every": "monthly"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "segment",
        "question": "Whose moves should we watch?",
        "options": [
          "Customer contacts",
          "All people in Audiences"
        ],
        "why": "People who liked you before are your warmest leads."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "linkedin_engagers",
    "name": "LinkedIn engagers",
    "job": "Signals",
    "description": "Every day, the people who commented on or reacted to posts by the LinkedIn accounts you watch: net new, fit-checked, with a work email.",
    "trigger": {
      "type": "schedule",
      "every": "daily"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "accounts",
        "question": "Which LinkedIn accounts should we watch? Paste profile or company page links, one per line.",
        "options": [],
        "free": true,
        "why": "People who engage with your competitors and the voices in your space are often about to buy."
      },
      {
        "field": "engaged",
        "question": "Who counts?",
        "options": [
          "Comments and reactions",
          "Comments only"
        ],
        "why": "Comments show more intent; reactions bring more people."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "x_engagers",
    "name": "X engagers",
    "job": "Signals",
    "description": "Every day, the people who replied to posts by the X accounts you watch: net new, fit-checked, with a work email when their profile names a company site.",
    "trigger": {
      "type": "schedule",
      "every": "daily"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "accounts",
        "question": "Which X accounts should we watch? Paste handles or links, one per line.",
        "options": [],
        "free": true,
        "why": "People who engage with your competitors and the voices in your space are often about to buy."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "inbound",
    "name": "Inbound lead: enrich, score, route",
    "job": "Inbound",
    "description": "When a form comes in, check it's a work email, score the company and send hot leads to Slack and everyone to your CRM.",
    "trigger": {
      "type": "webhook"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "industry",
        "question": "What kind of companies?",
        "options": [
          "B2B SaaS",
          "Fintech",
          "Professional services",
          "Healthcare tech"
        ],
        "why": "It's what the search and the fit check look for.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "slack",
        "question": "Where should hot leads go?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      },
      {
        "field": "crm",
        "question": "Add every lead to your CRM?",
        "options": [
          "HubSpot",
          "Salesforce",
          "No CRM"
        ],
        "why": "Nothing gets lost, and reps see the score."
      }
    ]
  },
  {
    "key": "precall",
    "name": "Pre-call research",
    "job": "Meeting prep",
    "description": "When a meeting is booked, research the company and its latest news, and post a brief to Slack.",
    "trigger": {
      "type": "webhook"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "slack",
        "question": "Where should the brief go?",
        "options": [
          "#sales",
          "#meetings",
          "DM the rep"
        ],
        "why": "So someone sees them the day they come in."
      }
    ]
  },
  {
    "key": "personalised",
    "name": "Personalized outbound to an account list",
    "job": "Outbound",
    "description": "For each account in a segment, research it, find the right person and write a first line from the research.",
    "trigger": {
      "type": "segment"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "segment",
        "question": "Which accounts should we watch?",
        "options": [
          "Target accounts",
          "All companies in Audiences"
        ],
        "why": "The play runs over this list on its schedule."
      },
      {
        "field": "personas",
        "question": "Who should we reach at each company?",
        "options": [
          "Founder or CEO",
          "Head of Growth",
          "CMO",
          "VP Sales"
        ],
        "multi": true,
        "why": "We only look up these roles."
      },
      {
        "field": "send",
        "question": "Where should the people go once you've reviewed them?",
        "options": [
          "Smartlead",
          "Instantly",
          "Just keep them in Audiences"
        ],
        "why": "You read every message before anything is sent."
      }
    ]
  },
  {
    "key": "crm_jobs",
    "name": "Keep CRM contacts current",
    "job": "CRM hygiene",
    "description": "Every month, check your contacts for job changes and update their records.",
    "trigger": {
      "type": "segment",
      "every": "monthly"
    },
    "entity": "person",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "segment",
        "question": "Which contacts?",
        "options": [
          "All people in Audiences",
          "Customer contacts"
        ],
        "why": "We check each one every month."
      },
      {
        "field": "crm",
        "question": "Update which CRM?",
        "options": [
          "HubSpot",
          "Salesforce",
          "Just Audiences"
        ],
        "why": "Changed jobs get written back."
      }
    ]
  },
  {
    "key": "scoring",
    "name": "Account scoring and routing",
    "job": "Scoring",
    "description": "Every week, score your accounts on fit and signals, put them in tiers and tell the team about the top ones.",
    "trigger": {
      "type": "segment",
      "every": "weekly"
    },
    "entity": "company",
    "needs": null,
    "hidden": false,
    "questions": [
      {
        "field": "segment",
        "question": "Which accounts should we watch?",
        "options": [
          "Target accounts",
          "All companies in Audiences"
        ],
        "why": "The play runs over this list on its schedule."
      },
      {
        "field": "industry",
        "question": "What kind of companies?",
        "options": [
          "B2B SaaS",
          "Fintech",
          "Professional services",
          "Healthcare tech"
        ],
        "why": "It's what the search and the fit check look for.",
        "free": true
      },
      {
        "field": "employees",
        "question": "What size companies?",
        "options": [
          "11 to 50",
          "51 to 200",
          "11 to 200",
          "201 to 1,000",
          "Not sure, suggest one"
        ],
        "why": "Keeps the list to companies the right size for you."
      },
      {
        "field": "slack",
        "question": "Post the hot ones to a Slack channel?",
        "options": [
          "#sales",
          "#outbound-review",
          "No Slack"
        ],
        "why": "So someone sees them the day they come in."
      }
    ]
  },
  {
    "key": "visitors",
    "name": "Website visitors to accounts",
    "job": "Inbound",
    "description": "Turn companies visiting your site into accounts, check fit and find the right person.",
    "trigger": {
      "type": "webhook"
    },
    "entity": "company",
    "needs": "Needs our snippet on your website",
    "hidden": false,
    "questions": []
  },
  {
    "key": "custom",
    "name": "Custom play",
    "job": "Custom",
    "description": "Built step by step by your team.",
    "trigger": {
      "type": "manual"
    },
    "entity": "company",
    "needs": null,
    "hidden": true,
    "questions": []
  }
]"###).expect("template metadata")
});
pub fn all() -> &'static [Template] {
    &ALL
}
pub fn get(key: &str) -> Option<&'static Template> {
    ALL.iter().find(|t| t.key == key)
}

// Fixed step definitions; answer-dependent fields are filled by build.
fn columns(key: &str) -> Vec<Value> {
    let text = match key {
        "tam" => {
            r###"[
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "employees": "{{employees}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    }
  },
  {
    "key": "about",
    "name": "What they sell",
    "kind": "research",
    "config": {
      "question": "What does {{domain}} sell, and to whom? One sentence."
    },
    "run_condition": "{{fit.verdict}} !== 'drop'"
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    },
    "run_condition": "{{fit.verdict}} === 'keep'"
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}} based on what they sell.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}",
        "about": "{{about}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "researched" => {
            r###"[
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "employees": "{{employees}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    }
  },
  {
    "key": "report",
    "name": "Research report",
    "kind": "research",
    "config": {
      "question": "Research report on {{company}} ({{domain}}): the business, how they sell, signals and gaps, each with its source.",
      "report": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "length": "full",
        "sources": [
          "site",
          "linkedin",
          "jobs",
          "news"
        ],
        "checks": []
      }
    },
    "run_condition": "{{fit.verdict}} === 'keep'"
  },
  {
    "key": "report_angle",
    "name": "Angle",
    "kind": "ai",
    "config": {
      "prompt": "",
      "context": {
        "company": "{{company}}",
        "report": "{{report}}",
        "offer": ""
      },
      "copy_check": true
    },
    "run_condition": "!!{{report.summary}}"
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    },
    "run_condition": "{{fit.verdict}} === 'keep'"
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}} from the research report.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}",
        "about": "{{report.business.text}}",
        "lead_with": "{{report_angle.text}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "websites" => {
            r###"[
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    }
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}}.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "lookalikes" => {
            r###"[
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "employees": "{{employees}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    }
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    },
    "run_condition": "{{fit.verdict}} === 'keep'"
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}}.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "hiring" => {
            r###"[
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "employees": "{{employees}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    }
  },
  {
    "key": "hiring",
    "name": "Hiring signal",
    "kind": "enrichment",
    "config": {
      "op": "hiring.signals",
      "input": {
        "domain": "{{domain}}",
        "roles": []
      }
    },
    "run_condition": "{{fit.verdict}} !== 'drop'"
  },
  {
    "key": "route",
    "name": "Route",
    "kind": "branch",
    "config": {
      "rules": [
        {
          "label": "Hiring now",
          "when": "{{fit.verdict}} === 'keep' && !!{{hiring.title}}"
        }
      ],
      "else": "Not now"
    }
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    },
    "run_condition": "{{route.label}} === 'Hiring now'"
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}} about their open {{hiring.title}} role.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}",
        "hiring": "{{hiring}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "funding_news" => {
            r###"[
  {
    "key": "funding",
    "name": "Funding",
    "kind": "enrichment",
    "config": {
      "op": "signal.funding",
      "input": {
        "domain": "{{domain}}"
      }
    }
  },
  {
    "key": "news",
    "name": "News",
    "kind": "enrichment",
    "config": {
      "op": "signal.news",
      "input": {
        "domain": "{{domain}}"
      }
    }
  },
  {
    "key": "route",
    "name": "Route",
    "kind": "branch",
    "config": {
      "rules": [
        {
          "label": "Just raised",
          "when": "!!{{funding.round}}"
        },
        {
          "label": "In the news",
          "when": "!!{{news.title}}"
        }
      ],
      "else": "Nothing new"
    }
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    },
    "run_condition": "{{route.label}} !== 'Nothing new'"
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}} about their news.",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}",
        "funding": "{{funding}}",
        "news": "{{news}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "champions" => {
            r###"[
  {
    "key": "job",
    "name": "Job change",
    "kind": "enrichment",
    "config": {
      "op": "signal.job_change",
      "input": {
        "full_name": "{{full_name}}",
        "company": "{{company}}",
        "linkedin": "{{linkedin}}"
      }
    }
  },
  {
    "key": "route",
    "name": "Route",
    "kind": "branch",
    "config": {
      "rules": [
        {
          "label": "Moved",
          "when": "!!{{job.changed}}"
        }
      ],
      "else": "Same job"
    }
  },
  {
    "key": "new_domain",
    "name": "New company",
    "kind": "formula",
    "config": {
      "expr": "{{job.new_domain}} || ''"
    },
    "run_condition": "{{route.label}} === 'Moved'"
  },
  {
    "key": "new_email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{full_name}}",
            "domain": "{{new_domain}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{full_name}}",
            "domain": "{{new_domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "{{route.label}} === 'Moved' && !!{{new_domain}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line congratulating {{full_name}} on the new role at {{job.new_company}}.",
      "context": {
        "full_name": "{{full_name}}",
        "new_company": "{{job.new_company}}",
        "title": "{{job.title}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{new_email.email}}"
  }
]"###
        }
        "linkedin_engagers" => {
            r###"[
  {
    "key": "fit",
    "name": "Buyer fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "headline": "{{headline}}",
        "title": "{{title}}",
        "company": "{{company}}",
        "engaged": "{{engaged}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.35
    }
  },
  {
    "key": "work_email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{full_name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{linkedin}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "{{fit.verdict}} === 'keep'"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{full_name}} ({{title}}). They recently engaged with a post on this topic: {{engaged}}. Lead with the topic and why it matters to someone in their role. Never mention that they commented or reacted, or whose post it was.",
      "context": {
        "full_name": "{{full_name}}",
        "title": "{{title}}",
        "company": "{{company}}",
        "engaged": "{{engaged}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{work_email.email}}"
  }
]"###
        }
        "x_engagers" => {
            r###"[
  {
    "key": "fit",
    "name": "Buyer fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "headline": "{{headline}}",
        "title": "{{title}}",
        "company": "{{company}}",
        "engaged": "{{engaged}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.35
    }
  },
  {
    "key": "work_email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{full_name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "{{fit.verdict}} === 'keep' && !!{{domain}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{full_name}} ({{title}}). They recently engaged with a post on this topic: {{engaged}}. Lead with the topic and why it matters to someone in their role. Never mention that they commented or reacted, or whose post it was.",
      "context": {
        "full_name": "{{full_name}}",
        "title": "{{title}}",
        "company": "{{company}}",
        "engaged": "{{engaged}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{work_email.email}}"
  }
]"###
        }
        "inbound" => {
            r###"[
  {
    "key": "work_email",
    "name": "Work email?",
    "kind": "formula",
    "config": {
      "expr": "!isFreeMail({{email}})"
    }
  },
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "title": "{{title}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    },
    "run_condition": "{{work_email}}"
  },
  {
    "key": "route",
    "name": "Route",
    "kind": "branch",
    "config": {
      "rules": [
        {
          "label": "Hot",
          "when": "{{fit.verdict}} === 'keep'"
        },
        {
          "label": "Nurture",
          "when": "{{fit.verdict}} === 'unsure'"
        }
      ],
      "else": "Not a fit"
    }
  }
]"###
        }
        "precall" => {
            r###"[
  {
    "key": "about",
    "name": "Company brief",
    "kind": "research",
    "config": {
      "question": "In two sentences: what does {{domain}} sell, to whom, and what changed there recently?"
    }
  },
  {
    "key": "news",
    "name": "News",
    "kind": "enrichment",
    "config": {
      "op": "signal.news",
      "input": {
        "domain": "{{domain}}"
      }
    }
  }
]"###
        }
        "personalised" => {
            r###"[
  {
    "key": "angle",
    "name": "Angle",
    "kind": "research",
    "config": {
      "question": "What is one specific, recent thing about {{domain}} a seller could mention? One sentence."
    }
  },
  {
    "key": "contact",
    "name": "Decision maker",
    "kind": "enrichment",
    "config": {
      "op": "decision_maker",
      "input": {
        "domain": "{{domain}}",
        "titles": []
      }
    }
  },
  {
    "key": "email",
    "name": "Work email",
    "kind": "waterfall",
    "config": {
      "steps": [
        {
          "op": "email.find",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}",
            "linkedin_url": "{{contact.linkedin}}"
          }
        },
        {
          "op": "email.pattern",
          "input": {
            "full_name": "{{contact.name}}",
            "domain": "{{domain}}"
          }
        }
      ],
      "verify": {
        "op": "email.verify",
        "input": {
          "email": "{{__value.email}}"
        },
        "accept": [
          "valid"
        ]
      },
      "max_cost_usd": 0.06
    },
    "run_condition": "!!{{contact.name}}"
  },
  {
    "key": "first_line",
    "name": "First line",
    "kind": "ai",
    "config": {
      "prompt": "Write a first line for {{contact.first_name}} at {{company}} using this: {{angle}}",
      "context": {
        "first_name": "{{contact.first_name}}",
        "company": "{{company}}",
        "angle": "{{angle}}"
      },
      "copy_check": true
    },
    "run_condition": "!!{{email.email}}"
  }
]"###
        }
        "crm_jobs" => {
            r###"[
  {
    "key": "job",
    "name": "Job change",
    "kind": "enrichment",
    "config": {
      "op": "signal.job_change",
      "input": {
        "full_name": "{{full_name}}",
        "company": "{{company}}",
        "linkedin": "{{linkedin}}"
      }
    }
  }
]"###
        }
        "scoring" => {
            r###"[
  {
    "key": "fit",
    "name": "ICP fit",
    "kind": "judge",
    "config": {
      "question": "",
      "context": {
        "company": "{{company}}",
        "domain": "{{domain}}",
        "employees": "{{employees}}"
      },
      "accept_above": 0.6,
      "reject_below": 0.3
    }
  },
  {
    "key": "hiring",
    "name": "Hiring signal",
    "kind": "enrichment",
    "config": {
      "op": "hiring.signals",
      "input": {
        "domain": "{{domain}}",
        "roles": [
          "growth",
          "marketing",
          "sales"
        ]
      }
    },
    "run_condition": "{{fit.verdict}} !== 'drop'"
  },
  {
    "key": "funding",
    "name": "Funding",
    "kind": "enrichment",
    "config": {
      "op": "signal.funding",
      "input": {
        "domain": "{{domain}}"
      }
    },
    "run_condition": "{{fit.verdict}} !== 'drop'"
  },
  {
    "key": "tier",
    "name": "Tier",
    "kind": "branch",
    "config": {
      "rules": [
        {
          "label": "Tier 1",
          "when": "{{fit.verdict}} === 'keep' && (!!{{hiring.title}} || !!{{funding.round}})"
        },
        {
          "label": "Tier 2",
          "when": "{{fit.verdict}} === 'keep'"
        }
      ],
      "else": "Tier 3"
    }
  }
]"###
        }
        "visitors" => r###"[]"###,
        _ => "[]",
    };
    serde_json::from_str(text).expect("step definitions")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    }
}
fn string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
        _ => v.to_string(),
    }
}
fn text(a: &Value, k: &str) -> String {
    a.get(k).map(string).unwrap_or_else(|| "undefined".into())
}
fn coalesce(a: &Value, k: &str, default: Value) -> Value {
    a.get(k)
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(default)
}
fn join(v: &Value, sep: &str) -> Result<String, String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|v| {
                    if v.is_null() {
                        String::new()
                    } else {
                        string(v)
                    }
                })
                .collect::<Vec<_>>()
                .join(sep)
        })
        .ok_or_else(|| "value.join is not a function".into())
}
fn number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => u8::from(*b).into(),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => {
            let s = string(v);
            if s.trim().is_empty() {
                0.0
            } else {
                s.trim().parse().unwrap_or(f64::NAN)
            }
        }
    }
}
fn range(a: &Value) -> String {
    let max = coalesce(a, "employees_max", json!(200));
    format!(
        "{} to {}",
        string(&coalesce(a, "employees_min", json!(11))),
        if number(&max) >= 100000.0 {
            "any size".into()
        } else {
            string(&max)
        }
    )
}
fn accounts(a: &Value) -> Result<Vec<String>, String> {
    let v = coalesce(a, "accounts", json!(""));
    let items = if let Some(arr) = v.as_array() {
        arr.iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "x.trim is not a function".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        string(&v).split(['\n', ',']).map(str::to_owned).collect()
    };
    Ok(items
        .iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect())
}
pub fn report_steps(o: &Value) -> Vec<Value> {
    let offer = if truth(&o["offer"]) {
        format!(" Our offer: {}", text(o, "offer"))
    } else {
        String::new()
    };
    let mut report = json!({"key":"report","name":"Research report","kind":"research","config":{"question":"Research report on {{company}} ({{domain}}): the business, how they sell, signals and gaps, each with its source.","report":{"company":"{{company}}","domain":"{{domain}}","length":coalesce(o,"length",json!("full")),"sources":["site","linkedin","jobs","news"],"checks":coalesce(o,"checks",json!([]))}}});
    if truth(&o["when"]) {
        report["run_condition"] = o["when"].clone();
    }
    vec![
        report,
        json!({"key":"report_angle","name":"Angle","kind":"ai","config":{"prompt":format!("Write the angle for {{{{company}}}}: where our offer meets their situation, from the research report. Two short sentences: what to lead with, and why it fits.{offer}"),"context":{"company":"{{company}}","report":"{{report}}","offer":coalesce(o,"offer",json!(""))},"copy_check":true},"run_condition":"!!{{report.summary}}"}),
    ]
}
pub fn build(key: &str, a: &Value) -> Result<Value, String> {
    let t = get(key).ok_or_else(|| format!("Unknown play template {key}"))?;
    if key == "custom" {
        return Err("A custom play has no template to build from".into());
    }
    let mut cols = columns(key);
    let mut source = json!({"type":"input"});
    if matches!(key, "tam" | "researched" | "hiring" | "lookalikes") {
        let max = number(&coalesce(a, "employees_max", json!(100000)));
        let capped = if max.is_nan() {
            Value::Null
        } else {
            serde_json::from_str(&max.min(100000.0).to_string()).unwrap_or(Value::Null)
        };
        let keywords = if key == "lookalikes" {
            let mut k = vec![json!(format!("companies like {}", text(a, "seeds")))];
            if truth(&a["industry"]) {
                k.push(a["industry"].clone());
            }
            k
        } else {
            vec![coalesce(a, "industry", json!("companies"))]
        };
        source = json!({"type":"search","search":{"keywords":keywords,"employees_max":capped},"limit":25});
        for k in ["countries", "employees_min"] {
            if let Some(v) = a.get(k) {
                source["search"][k] = v.clone();
            }
        }
    }
    let social = matches!(key, "linkedin_engagers" | "x_engagers");
    if social {
        source = json!({"type":"engagers","platform":if key=="linkedin_engagers" {"linkedin"} else {"x"},"accounts":accounts(a)?,"kinds":if key=="x_engagers" {json!(["reply"])} else if a["engaged"]=="Comments only" {json!(["comment"])} else {json!(["comment","reaction"])},"min_hours":24,"max_hours":72,"posts_per_account":3});
    }
    for c in &mut cols {
        match c["key"].as_str().unwrap_or("") {
            "fit" if social => {
                let offer = if truth(&a["offer"]) {
                    format!(" ({})", text(a, "offer"))
                } else {
                    String::new()
                };
                let who = join(&coalesce(a, "personas", json!(["decision-maker"])), " or ")?;
                c["config"]["question"] = json!(format!(
                    "Is {{{{full_name}}}} ({{{{headline}}}}) likely to buy what we sell{offer} for their company: a {who} or close to it, at a real company, and not a student, job seeker, recruiter, consultant selling to the same buyers, or someone who works at {{{{watched}}}}?"
                ));
            }
            "fit" => {
                let industry = coalesce(
                    a,
                    "industry",
                    if key == "lookalikes" {
                        json!(format!("similar to {}", text(a, "seeds")))
                    } else {
                        json!("good-fit")
                    },
                );
                let suffix = if key == "inbound" {
                    ", and is {{title}} someone who buys".into()
                } else if a["exclusions"].as_array().is_some_and(|x| !x.is_empty())
                    || a["exclusions"].as_str().is_some_and(|x| !x.is_empty())
                {
                    format!(", and not one of: {}", join(&a["exclusions"], ", ")?)
                } else {
                    String::new()
                };
                c["config"]["question"] = json!(format!(
                    "Is {{{{company}}}} a {} company with {} employees{suffix}?",
                    string(&industry),
                    range(a)
                ));
            }
            "contact" => {
                c["config"]["input"]["titles"] = coalesce(a, "personas", json!(["Founder or CEO"]))
            }
            "hiring" if key == "hiring" => {
                c["config"]["input"]["roles"] = coalesce(a, "roles", json!(["growth"]))
            }
            _ => {}
        }
    }
    if key == "researched" {
        let r = report_steps(&json!({"offer":a["offer"],"when":"{{fit.verdict}} === 'keep'"}));
        cols.splice(1..3, r);
    }
    let mut destinations = Vec::new();
    if matches!(
        key,
        "tam"
            | "researched"
            | "websites"
            | "lookalikes"
            | "hiring"
            | "funding_news"
            | "champions"
            | "linkedin_engagers"
            | "x_engagers"
            | "personalised"
    ) && truth(&a["send"])
        && a["send"] != "Just keep them in Audiences"
    {
        destinations.push(json!({"type":"sequencer","label":format!("Review, then {}",text(a,"send")),"when":"!!{{first_line}}","config":{"app":text(a,"send").to_lowercase()}}));
    }
    let when = match key {
        "hiring" => Some("{{route.label}} === 'Hiring now'"),
        "funding_news" => Some("{{route.label}} !== 'Nothing new'"),
        "champions" => Some("{{route.label}} === 'Moved'"),
        "linkedin_engagers" | "x_engagers" => Some("{{fit.verdict}} === 'keep'"),
        "inbound" => Some("{{route.label}} === 'Hot'"),
        "precall" => Some("true"),
        "scoring" => Some("{{tier.label}} === 'Tier 1'"),
        _ => None,
    };
    if let Some(when) = when
        && truth(&a["slack"])
        && a["slack"] != "No Slack"
    {
        destinations.push(json!({"type":"slack","label":format!("Post to {}",text(a,"slack")),"when":when,"config":{"channel":a["slack"]}}));
    }
    if matches!(key, "inbound" | "crm_jobs")
        && truth(&a["crm"])
        && a["crm"]
            != if key == "inbound" {
                "No CRM"
            } else {
                "Just Audiences"
            }
    {
        let mut d = json!({"type":"crm","label":format!("{} {}",if key=="inbound" {"Add to"} else {"Update"},text(a,"crm")),"config":{"app":text(a,"crm").to_lowercase()}});
        if key == "crm_jobs" {
            d["when"] = json!("!!{{job.changed}}");
        }
        destinations.push(d);
    }
    Ok(
        json!({"entity":t.entity,"source":source,"columns":cols,"writeback":true,"destinations":destinations}),
    )
}

pub fn summary(key: &str, a: &Value) -> Result<String, String> {
    if get(key).is_none() {
        return Err(format!("Unknown play template {key}"));
    }
    let li = key == "linkedin_engagers";
    Ok(match key {
        "tam" => format!(
            "Find {} companies with {} employees in {}, check fit, research each, find {}, find emails and write a first line.",
            text(a, "industry"),
            range(a),
            join(&coalesce(a, "countries", json!([])), ", ")?,
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "researched" => format!(
            "Find {} companies with {} employees in {}, check fit, write a research report on each that fits, find {}, find emails and write a first line from the report.",
            text(a, "industry"),
            range(a),
            join(&coalesce(a, "countries", json!([])), ", ")?,
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "websites" => format!(
            "For each website you upload, find {} and their verified email.",
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "lookalikes" => format!(
            "Find companies like {}, check fit, find {} and their emails.",
            text(a, "seeds"),
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "hiring" => format!(
            "Every week: {} companies ({} employees) hiring for {}; reach {} with a line about the role.",
            text(a, "industry"),
            range(a),
            join(&coalesce(a, "roles", json!([])), ", ")?,
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "funding_news" => format!(
            "Every week over {}: check for funding and news; when there's something, reach {} about it.",
            string(&coalesce(a, "segment", json!("your accounts"))),
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "champions" => format!(
            "Every month over {}: check who changed jobs; for each, find the new work email and write a line about the move.",
            string(&coalesce(a, "segment", json!("your contacts")))
        ),
        "linkedin_engagers" => format!(
            "Every day: read new posts from {} {} accounts, take the people who {} (net new only), keep the {}, find their work email and write a first line. Capped each day by your plan.",
            accounts(a)?.len(),
            if li { "LinkedIn" } else { "X" },
            if li {
                if a["engaged"] == "Comments only" {
                    "commented"
                } else {
                    "commented or reacted"
                }
            } else {
                "replied"
            },
            join(&coalesce(a, "personas", json!(["buyers"])), " and ")?
        ),
        "x_engagers" => format!(
            "Every day: read new posts from {} {} accounts, take the people who {} (net new only), keep the {}, find their work email and write a first line. Capped each day by your plan.",
            accounts(a)?.len(),
            if li { "LinkedIn" } else { "X" },
            if li {
                if a["engaged"] == "Comments only" {
                    "commented"
                } else {
                    "commented or reacted"
                }
            } else {
                "replied"
            },
            join(&coalesce(a, "personas", json!(["buyers"])), " and ")?
        ),
        "inbound" => format!(
            "When a form comes in: check the email, score fit ({}, {} employees), hot leads to {}, everyone to {}.",
            text(a, "industry"),
            range(a),
            text(a, "slack"),
            text(a, "crm")
        ),
        "precall" => format!(
            "When a meeting is booked: research the company and recent news, post a brief to {}.",
            text(a, "slack")
        ),
        "personalised" => format!(
            "Over {}: research each, find {} and write a first line from the research.",
            string(&coalesce(a, "segment", json!("your accounts"))),
            join(&coalesce(a, "personas", json!([])), " or ")?
        ),
        "crm_jobs" => format!(
            "Every month over {}: check for job changes and update {}.",
            text(a, "segment"),
            text(a, "crm")
        ),
        "scoring" => format!(
            "Every week over {}: score fit, check hiring and funding, tier each account, post Tier 1 to {}.",
            text(a, "segment"),
            text(a, "slack")
        ),
        "visitors" => String::new(),
        "custom" => String::new(),
        _ => unreachable!(),
    })
}
