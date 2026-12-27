___TERMS_OF_SERVICE___

By creating or modifying this file you agree to Google Tag Manager's Community
Template Gallery Developer Terms of Service available at
https://developers.google.com/tag-manager/gallery-tos (or such other URL as
Google may provide), as modified from time to time.


___INFO___

{
  "type": "TAG",
  "id": "cvt_temp_public_id",
  "version": 1,
  "securityGroups": [],
  "displayName": "GTM Engineers ABM",
  "categories": ["ANALYTICS", "PERSONALIZATION"],
  "brand": {
    "id": "brand_dummy",
    "displayName": "GTM Engineers"
  },
  "description": "Counts visits from your target accounts and shows their personalised headline, logos, case study and button. One small script, one beacon per page view, no cookies. Waits for analytics consent in the EU and UK.",
  "containerContexts": [
    "WEB"
  ]
}


___TEMPLATE_PARAMETERS___

[
  {
    "type": "TEXT",
    "name": "appUrl",
    "displayName": "App address",
    "simpleValueType": true,
    "defaultValue": "https://app.your-domain.example",
    "help": "Where your GTM Engineers app runs, e.g. https://app.your-domain.example (no trailing slash). The template downloaded from the app has it filled in. If you change it, change the Injects Scripts permission to match.",
    "valueValidators": [
      {
        "type": "NON_EMPTY"
      },
      {
        "type": "REGEX",
        "args": [
          "^https://[^/]+$"
        ]
      }
    ]
  },
  {
    "type": "TEXT",
    "name": "tagKey",
    "displayName": "Tag key",
    "simpleValueType": true,
    "help": "Copy it from GTM Engineers › ABM › Website tag. It starts with gtme_ and is not a secret.",
    "valueValidators": [
      {
        "type": "NON_EMPTY"
      },
      {
        "type": "REGEX",
        "args": [
          "^gtme_[A-Za-z0-9_-]{8,40}$"
        ]
      }
    ]
  },
  {
    "type": "CHECKBOX",
    "name": "requireConsent",
    "checkboxText": "Require consent in the EU and UK (wait for analytics_storage)",
    "simpleValueType": true,
    "defaultValue": true,
    "help": "On: the tag loads only once analytics_storage is granted. Set your consent banner's Consent Mode defaults to denied for the EEA and UK so visitors elsewhere aren't kept waiting. Off: the tag loads at once and our server still drops EU and UK visits without consent."
  }
]


___SANDBOXED_JS_FOR_WEB_TEMPLATE___

const injectScript = require('injectScript');
const isConsentGranted = require('isConsentGranted');
const addConsentListener = require('addConsentListener');
const createQueue = require('createQueue');
const encodeUriComponent = require('encodeUriComponent');

const LOADER = data.appUrl + '/api/abm/tag/js?k=';
const push = createQueue('gtmeq');
let fired = false;

const load = (granted) => {
  if (fired) return;
  fired = true;
  if (granted) push(['consent', true]);
  injectScript(LOADER + encodeUriComponent(data.tagKey), data.gtmOnSuccess, data.gtmOnFailure, 'gtme');
};

if (isConsentGranted('analytics_storage')) {
  load(true);
} else if (data.requireConsent) {
  // Wait for the visitor's yes; the tag itself is done (nothing loads, nothing is sent, nothing is stored).
  addConsentListener('analytics_storage', (consentType, granted) => {
    if (granted) load(true);
  });
  data.gtmOnSuccess();
} else {
  load(false);
}


___WEB_PERMISSIONS___

[
  {
    "instance": {
      "key": {
        "publicId": "inject_script",
        "versionId": "1"
      },
      "param": [
        {
          "key": "urls",
          "value": {
            "type": 2,
            "listItem": [
              {
                "type": 1,
                "string": "https://app.your-domain.example/api/abm/tag/js*"
              }
            ]
          }
        }
      ]
    },
    "clientAnnotations": {
      "isEditedByUser": true
    },
    "isRequired": true
  },
  {
    "instance": {
      "key": {
        "publicId": "access_consent",
        "versionId": "1"
      },
      "param": [
        {
          "key": "consentTypes",
          "value": {
            "type": 2,
            "listItem": [
              {
                "type": 3,
                "mapKey": [
                  {
                    "type": 1,
                    "string": "consentType"
                  },
                  {
                    "type": 1,
                    "string": "read"
                  },
                  {
                    "type": 1,
                    "string": "write"
                  }
                ],
                "mapValue": [
                  {
                    "type": 1,
                    "string": "analytics_storage"
                  },
                  {
                    "type": 8,
                    "boolean": true
                  },
                  {
                    "type": 8,
                    "boolean": false
                  }
                ]
              }
            ]
          }
        }
      ]
    },
    "clientAnnotations": {
      "isEditedByUser": true
    },
    "isRequired": true
  },
  {
    "instance": {
      "key": {
        "publicId": "access_globals",
        "versionId": "1"
      },
      "param": [
        {
          "key": "keys",
          "value": {
            "type": 2,
            "listItem": [
              {
                "type": 3,
                "mapKey": [
                  {
                    "type": 1,
                    "string": "key"
                  },
                  {
                    "type": 1,
                    "string": "read"
                  },
                  {
                    "type": 1,
                    "string": "write"
                  },
                  {
                    "type": 1,
                    "string": "execute"
                  }
                ],
                "mapValue": [
                  {
                    "type": 1,
                    "string": "gtmeq"
                  },
                  {
                    "type": 8,
                    "boolean": true
                  },
                  {
                    "type": 8,
                    "boolean": true
                  },
                  {
                    "type": 8,
                    "boolean": false
                  }
                ]
              }
            ]
          }
        }
      ]
    },
    "clientAnnotations": {
      "isEditedByUser": true
    },
    "isRequired": true
  }
]


___TESTS___

scenarios:
- name: Loads at once when consent is granted
  code: |-
    mock('isConsentGranted', (type) => true);
    let injected = '';
    mock('injectScript', (url, onSuccess) => { injected = url; onSuccess(); });
    runCode({ appUrl: 'https://app.your-domain.example', tagKey: 'gtme_abcdefghijklmnop', requireConsent: true });
    assertThat(injected).isEqualTo('https://app.your-domain.example/api/abm/tag/js?k=gtme_abcdefghijklmnop');
    assertApi('gtmOnSuccess').wasCalled();
- name: Waits for consent when required
  code: |-
    mock('isConsentGranted', (type) => false);
    let listener;
    mock('addConsentListener', (type, fn) => { listener = fn; });
    let injected = 0;
    mock('injectScript', (url, onSuccess) => { injected++; onSuccess(); });
    runCode({ appUrl: 'https://app.your-domain.example', tagKey: 'gtme_abcdefghijklmnop', requireConsent: true });
    assertThat(injected).isEqualTo(0);
    listener('analytics_storage', false);
    assertThat(injected).isEqualTo(0);
    listener('analytics_storage', true);
    listener('analytics_storage', true);
    assertThat(injected).isEqualTo(1);
- name: Loads without consent when not required (server drops EU and UK)
  code: |-
    mock('isConsentGranted', (type) => false);
    let injected = 0;
    mock('injectScript', (url, onSuccess) => { injected++; onSuccess(); });
    runCode({ appUrl: 'https://app.your-domain.example', tagKey: 'gtme_abcdefghijklmnop', requireConsent: false });
    assertThat(injected).isEqualTo(1);


___NOTES___

GTM Engineers ABM tag. The loader it injects: no cookies; at most a random
sessionStorage id and the ?a= account link token; one beacon per page view; swaps only elements marked
data-gtme-slot="h1|sub|logos|case|cta", hidden for at most 400 ms.
