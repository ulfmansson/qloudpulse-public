using System.Text;

namespace Qloudpulse.Api.Generated.Models
{
    // Hand-written half of the generated Problem (a partial class; Generated/Models/Problem.cs is Kiota's). Kiota gives
    // the exception no message of its own, so ToString says what the refusal was.
    public partial class Problem
    {
        /// <summary>The status, title, detail and type of the refusal, for logs.</summary>
        public override string ToString()
        {
            var s = new StringBuilder("Problem ");
            s.Append(Status ?? ResponseStatusCode);
            if (!string.IsNullOrEmpty(Title))
            {
                s.Append(' ').Append(Title);
            }
            if (!string.IsNullOrEmpty(Detail))
            {
                s.Append(": ").Append(Detail);
            }
            s.Append(" (").Append(string.IsNullOrEmpty(Type) ? "about:blank" : Type).Append(')');
            return s.ToString();
        }
    }
}
