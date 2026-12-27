/** Filter choices shared by Outbound's search and set-up. A file with no imports: outbound-setup and outbound-search reach
 *  each other through other components, and under webpack that loop read these lists before they existed. */
export const SIZES = ["1-10", "11-50", "51-200", "201-500", "501-1,000", "1,001-5,000", "5,001-10,000", "10,001+"];
export const INDUSTRIES = ["Information Technology", "Professional and Business Services", "Marketing & Advertising", "Manufacturing", "Retail", "Finance and Banking", "Health and Pharmaceuticals",
  "Creative Arts and Entertainment", "Transportation and Logistics", "Automotive", "Software", "Legal services", "Education", "Real Estate", "Construction", "Energy and Utilities", "Hospitality",
  "Insurance", "Telecommunications", "Media and Publishing", "Non-profit", "Government", "Agriculture", "Wholesale"];
// Suggestions for the dropdowns; typing adds anything else.
export const TITLES = ["CEO", "Founder", "Co-Founder", "CTO", "CFO", "COO", "CMO", "CRO", "Chief Revenue Officer", "VP Sales", "VP Marketing", "VP Engineering", "VP Operations", "VP Product", "Head of Sales", "Head of Marketing",
  "Head of Growth", "Head of Demand Generation", "Head of Operations", "Head of Product", "Head of People", "Head of Finance", "Sales Director", "Marketing Director", "Director of Sales", "Director of Marketing",
  "Revenue Operations Manager", "Sales Operations Manager", "Marketing Manager", "Growth Marketing Manager", "Product Marketing Manager", "Account Executive", "Sales Development Representative",
  "Business Development Manager", "Customer Success Manager", "Engineering Manager", "Product Manager", "HR Manager", "Recruiter", "Procurement Manager", "General Counsel", "Owner", "Managing Director", "Partner", "President"];
export const COUNTRIES = ["United States", "United Kingdom", "Canada", "Germany", "France", "Netherlands", "Spain", "Italy", "Ireland", "Sweden", "Norway", "Denmark", "Finland", "Switzerland", "Austria", "Belgium", "Poland",
  "Portugal", "Czechia", "Israel", "United Arab Emirates", "Saudi Arabia", "India", "Singapore", "Australia", "New Zealand", "Japan", "South Korea", "China", "Hong Kong", "Indonesia", "Malaysia", "Philippines",
  "Vietnam", "Thailand", "Brazil", "Mexico", "Argentina", "Chile", "Colombia", "South Africa", "Nigeria", "Kenya", "Egypt", "Turkey"];
